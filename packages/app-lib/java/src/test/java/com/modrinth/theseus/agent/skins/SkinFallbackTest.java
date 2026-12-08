package com.modrinth.theseus.agent.skins;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertNotNull;
import static org.junit.jupiter.api.Assertions.assertNull;
import static org.junit.jupiter.api.Assertions.assertThrows;
import static org.junit.jupiter.api.Assertions.assertTimeoutPreemptively;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.modrinth.theseus.agent.transformers.SessionServiceTransformer;
import com.mojang.authlib.GameProfile;
import com.mojang.authlib.minecraft.InsecureTextureException;
import com.mojang.authlib.minecraft.MinecraftProfileTexture;
import com.mojang.authlib.minecraft.MinecraftProfileTextures;
import com.mojang.authlib.properties.Property;
import com.mojang.authlib.yggdrasil.YggdrasilMinecraftSessionService;
import com.sun.net.httpserver.HttpServer;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.lang.reflect.InvocationTargetException;
import java.net.InetSocketAddress;
import java.nio.charset.Charset;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.UUID;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import org.junit.jupiter.api.AfterAll;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Test;
import org.objectweb.asm.ClassReader;
import org.objectweb.asm.ClassWriter;

/**
 * End-to-end cover for the skin fallback: the transformer's rewrite, the hook's reflection, and the
 * lookup itself, against a skin system stubbed out on a local socket.
 *
 * <p>What it cannot cover is the game: whether a given Minecraft build calls {@code getTextures} at
 * all is the game's business, and it does. What it does pin down is that a profile arriving without
 * textures leaves with them, that one arriving with textures nobody here can verify does too rather
 * than throwing its way to Steve, that one arriving with textures that are fine is left exactly as
 * it was, and that all of this holds for both places authlib has kept {@code getTextures}.
 */
class SkinFallbackTest {
    private static final String TARGET = "com.mojang.authlib.yggdrasil.YggdrasilMinecraftSessionService";
    private static final String INTERFACE_TARGET = "com.mojang.authlib.minecraft.MinecraftSessionService";
    private static final String INTERFACE_IMPLEMENTATION = "com.mojang.authlib.yggdrasil.YggdrasilSessionService";

    private static final String LOOKED_UP_SKIN = "http://textures.example/looked-up.png";
    private static final String RESPONSE =
            "{\"SKIN\":{\"url\":\"" + LOOKED_UP_SKIN + "\",\"metadata\":{\"model\":\"slim\"}}}";

    private static final List<String> requestedPaths = Collections.synchronizedList(new ArrayList<>());
    private static final List<String> firstSourcePaths = Collections.synchronizedList(new ArrayList<>());

    /** Knows nobody, so every lookup has to fall through to the one after it. */
    private static HttpServer emptySource;

    private static HttpServer server;
    private static Object service;
    private static Object interfaceService;

    @BeforeAll
    static void startStubSkinSystem() throws Exception {
        emptySource = serve(firstSourcePaths, null);
        server = serve(requestedPaths, RESPONSE);

        // Read by SkinSource when it is first touched, which is why this has to
        // happen before the hook runs for the first time.
        System.setProperty(
                "noctrinth.skins.source",
                "http://127.0.0.1:" + emptySource.getAddress().getPort() + ",http://127.0.0.1:"
                        + server.getAddress().getPort());

        service = transformedService();
        interfaceService = transformedInterfaceService();
    }

    @AfterAll
    static void stopStubSkinSystem() throws Exception {
        if (emptySource != null) {
            emptySource.stop(0);
        }
        if (server != null) {
            server.stop(0);
        }
        System.clearProperty("noctrinth.skins.source");
    }

    @Test
    void fillsInTexturesTheServerDidNotSend() throws Exception {
        final MinecraftProfileTexture skin = skinOf(getTextures(new GameProfile("Offline_One", false), true));

        assertNotNull(skin, "a profile with no textures should have come back with one");
        assertEquals(LOOKED_UP_SKIN, LocalTextures.sourceOf(skin.getUrl()));
        assertEquals("slim", skin.getMetadata("model"), "slim arms should survive the round trip");
        assertTrue(requestedPaths.contains("/textures/Offline_One"), "the lookup should go by name");
        assertTrue(
                firstSourcePaths.contains("/textures/Offline_One"),
                "the source listed first should have been asked first");
    }

    @Test
    void fillsInTheSkinWhilePreservingTheServersCape() {
        final String capeUrl = "http://textures.example/server-cape.png";
        final MinecraftProfileTexture cape = new MinecraftProfileTexture(capeUrl, Collections.emptyMap());
        final GameProfile profile = new GameProfile("Cape_Only", false);
        final Map<?, ?> legacy = (Map<?, ?>)
                SkinHooks.fillTextures(Collections.singletonMap(MinecraftProfileTexture.Type.CAPE, cape), profile);
        assertEquals(LOOKED_UP_SKIN, LocalTextures.sourceOf(skinOf(legacy).getUrl()));
        assertEquals(
                capeUrl,
                LocalTextures.sourceOf(
                        ((MinecraftProfileTexture) legacy.get(MinecraftProfileTexture.Type.CAPE)).getUrl()));

        final MinecraftProfileTextures modern = (MinecraftProfileTextures) SkinHooks.unpackTextures(
                new MinecraftProfileTextures(null, cape, null, MinecraftProfileTextures.SignatureState.SIGNED),
                SkinHooks.packTextures(null, profile));
        assertEquals(LOOKED_UP_SKIN, LocalTextures.sourceOf(modern.skin().getUrl()));
        assertEquals(capeUrl, LocalTextures.sourceOf(modern.cape().getUrl()));
        assertEquals(MinecraftProfileTextures.SignatureState.SIGNED, modern.signatureState());
    }

    @Test
    void identifiedProfileDoesNotInheritTheSameNamesOfflineSkin() throws Exception {
        final String name = "Shared_Name";
        final UUID offlineId = UUID.nameUUIDFromBytes(("OfflinePlayer:" + name).getBytes("UTF-8"));
        final GameProfile offline = new GameProfile(offlineId, name);
        assertNotNull(unpackTextures(SkinHooks.packTextures(null, offline)).skin());

        final GameProfile identified = new GameProfile(UUID.randomUUID(), name);
        assertNull(unpackTextures(SkinHooks.packTextures(null, identified)).skin());
    }

    @Test
    void startsTheNextSourceWhileTheFirstIsWaiting() throws Exception {
        final String path = "/textures/Parallel";
        final CountDownLatch nextSourceStarted = new CountDownLatch(1);
        final String preferred = "http://textures.example/preferred.png";
        final byte[] preferredBody = ("{\"SKIN\":{\"url\":\"" + preferred + "\"}}").getBytes("UTF-8");
        emptySource.createContext(path, exchange -> {
            try {
                if (nextSourceStarted.await(2, TimeUnit.SECONDS)) {
                    exchange.sendResponseHeaders(200, preferredBody.length);
                    exchange.getResponseBody().write(preferredBody);
                } else {
                    exchange.sendResponseHeaders(204, -1);
                }
            } catch (InterruptedException interrupted) {
                Thread.currentThread().interrupt();
            } finally {
                exchange.close();
            }
        });
        server.createContext(path, exchange -> {
            nextSourceStarted.countDown();
            exchange.sendResponseHeaders(204, -1);
            exchange.close();
        });
        try {
            final SkinSource.Texture skin =
                    SkinSource.lookupPatiently("Parallel").get("SKIN");
            assertNotNull(skin, "the preferred source can only answer after the next one starts");
            assertEquals(preferred, skin.url);
        } finally {
            emptySource.removeContext(path);
            server.removeContext(path);
        }
    }

    @Test
    void leavesTexturesTheServerSentAlone() throws Exception {
        final MinecraftProfileTexture skin = skinOf(getTextures(new GameProfile("Signed_One", true), true));

        assertEquals(
                YggdrasilMinecraftSessionService.SERVER_SKIN,
                LocalTextures.sourceOf(skin.getUrl()),
                "a signed skin must not be second-guessed");
    }

    /**
     * The cross-account case, and the reason the wrapper catches: an Ely.by player's textures are
     * signed by a key a licensed client does not have, so authlib throws instead of returning and
     * the game reads that as no skin at all.
     */
    @Test
    void fillsInTexturesAuthlibRefusedToHandOver() throws Exception {
        final MinecraftProfileTexture skin = skinOf(getTextures(GameProfile.unverifiable("Insecure_One"), true));

        assertNotNull(skin, "a profile whose textures could not be verified should still get one");
        assertEquals(LOOKED_UP_SKIN, LocalTextures.sourceOf(skin.getUrl()));
    }

    /** With nothing to put in its place, the caller has to see exactly what it would have seen. */
    @Test
    void passesTheFailureOnWhenTheNameCannotBeAskedAbout() {
        final InvocationTargetException thrown = assertThrows(
                InvocationTargetException.class, () -> getTextures(GameProfile.unverifiable("no lookup"), true));

        assertTrue(
                thrown.getCause() instanceof InsecureTextureException,
                "the original failure should have been passed on, not swallowed: " + thrown.getCause());
    }

    /** Ely.by hands out names Mojang would not, and they are still worth asking about. */
    @Test
    void asksAboutNamesMojangWouldNotIssue() throws Exception {
        getTextures(new GameProfile("Ely-By.Guy", false), true);

        assertTrue(requestedPaths.contains("/textures/Ely-By.Guy"), "a name with a dash should have been looked up");
    }

    @Test
    void fillsInTheModernTexturesObject() throws Exception {
        final MinecraftProfileTextures textures =
                (MinecraftProfileTextures) getTextures(new GameProfile("Offline_Two", false));

        assertNotNull(textures.skin(), "a profile with no textures should have come back with one");
        assertEquals(LOOKED_UP_SKIN, LocalTextures.sourceOf(textures.skin().getUrl()));
        assertNull(textures.cape(), "nothing was said about a cape");
        assertEquals(
                MinecraftProfileTextures.SignatureState.SIGNED,
                textures.signatureState(),
                "a skin the client does not count as trusted is one it throws away");
    }

    @Test
    void leavesTheModernTexturesObjectAloneWhenItIsFilled() throws Exception {
        final MinecraftProfileTextures textures =
                (MinecraftProfileTextures) getTextures(new GameProfile("Signed_Two", true));

        assertEquals(
                YggdrasilMinecraftSessionService.SERVER_SKIN,
                LocalTextures.sourceOf(textures.skin().getUrl()));
        assertEquals(MinecraftProfileTextures.SignatureState.SIGNED, textures.signatureState());
    }

    /** From 1.20.2 on, {@code getTextures} is a default method on the interface instead. */
    @Test
    void fillsInTexturesWhereTheDefaultMethodLives() throws Exception {
        final MinecraftProfileTextures textures = (MinecraftProfileTextures) interfaceService
                .getClass()
                .getMethod("getTextures", GameProfile.class)
                .invoke(interfaceService, new GameProfile("Offline_Three", false));

        assertNotNull(textures.skin(), "the interface's default method should have been wrapped too");
        assertEquals(LOOKED_UP_SKIN, LocalTextures.sourceOf(textures.skin().getUrl()));
    }

    @Test
    void leavesTheInterfaceAloneWhenTheServerAnswered() throws Exception {
        final MinecraftProfileTextures textures = (MinecraftProfileTextures) interfaceService
                .getClass()
                .getMethod("getTextures", GameProfile.class)
                .invoke(interfaceService, new GameProfile("Signed_Three", true));

        assertEquals(
                YggdrasilMinecraftSessionService.SERVER_SKIN,
                LocalTextures.sourceOf(textures.skin().getUrl()));
    }

    /**
     * How the client has asked since 1.20.2: for the profile's textures property, and then for
     * what is inside it. A profile from an offline server has no property at all, and without one
     * there is nothing to unpack and nowhere for a lookup to happen.
     */
    @Test
    void fillsInTexturesTheWayTheClientAsksForThemNow() throws Exception {
        final Object packed = getPackedTextures(new GameProfile("Offline_Four", false));
        assertNotNull(packed, "a profile carrying no property should have been given one to unpack");

        final MinecraftProfileTextures textures = unpackTextures(packed);

        assertNotNull(textures.skin(), "unpacking should have gone looking for a skin");
        assertEquals(LOOKED_UP_SKIN, LocalTextures.sourceOf(textures.skin().getUrl()));
    }

    /**
     * Textures authlib will not unpack — signed by the wrong key, or hosted somewhere it does not
     * allow, which is every Ely.by skin as a licensed client sees it.
     */
    @Test
    void fillsInTexturesAuthlibWouldNotUnpack() throws Exception {
        final Object packed = getPackedTextures(GameProfile.unverifiable("Insecure_Two"));
        final MinecraftProfileTextures textures = unpackTextures(packed);

        assertNotNull(textures.skin(), "textures that were refused should have been replaced");
        assertEquals(LOOKED_UP_SKIN, LocalTextures.sourceOf(textures.skin().getUrl()));
    }

    @Test
    void leavesUnpackedTexturesAloneWhenAuthlibAcceptedThem() throws Exception {
        final Object packed = getPackedTextures(new GameProfile("Signed_Four", true));

        assertEquals(
                YggdrasilMinecraftSessionService.SERVER_SKIN,
                LocalTextures.sourceOf(unpackTextures(packed).skin().getUrl()),
                "a skin authlib was happy with must not be second-guessed");
    }

    /** The launcher names the player before the game starts, so their own skin is never the slow one. */
    @Test
    void warmsANameBeforeAnythingAsksAboutIt() throws Exception {
        SkinSource.prefetch("Warmed_One");

        // Wait for the cache, not just the request arriving at the server.
        assertTimeoutPreemptively(Duration.ofSeconds(10), () -> {
            while (SkinSource.remembered("Warmed_One") == null) {
                Thread.sleep(10);
            }
        });
        assertTrue(requestedPaths.contains("/textures/Warmed_One"), "the name should have been looked up on its own");

        final int asked = countRequests("/textures/Warmed_One");
        assertFalse(SkinSource.lookup("Warmed_One").isEmpty(), "the answer should have been waiting");
        assertEquals(asked, countRequests("/textures/Warmed_One"), "and it should not have been asked for again");
    }

    @Test
    void asksAboutEachNameOnlyOnce() throws Exception {
        getTextures(new GameProfile("Cached_One", false), true);
        final int afterFirst = countRequests("/textures/Cached_One");
        getTextures(new GameProfile("Cached_One", false), true);

        assertEquals(afterFirst, countRequests("/textures/Cached_One"), "the second lookup should be cached");
    }

    @SuppressWarnings("unchecked")
    private static MinecraftProfileTexture skinOf(Object textures) {
        return ((Map<MinecraftProfileTexture.Type, MinecraftProfileTexture>) textures)
                .get(MinecraftProfileTexture.Type.SKIN);
    }

    private static Object getTextures(GameProfile profile, boolean requireSecure) throws Exception {
        return service.getClass()
                .getMethod("getTextures", GameProfile.class, boolean.class)
                .invoke(service, profile, requireSecure);
    }

    private static Object getTextures(GameProfile profile) throws Exception {
        return service.getClass().getMethod("getTextures", GameProfile.class).invoke(service, profile);
    }

    private static Object getPackedTextures(GameProfile profile) throws Exception {
        return service.getClass()
                .getMethod("getPackedTextures", GameProfile.class)
                .invoke(service, profile);
    }

    private static MinecraftProfileTextures unpackTextures(Object property) throws Exception {
        return (MinecraftProfileTextures)
                service.getClass().getMethod("unpackTextures", Property.class).invoke(service, property);
    }

    private static int countRequests(String path) {
        int count = 0;
        synchronized (requestedPaths) {
            for (final String requested : requestedPaths) {
                if (requested.equals(path)) {
                    count++;
                }
            }
        }
        return count;
    }

    /** The patched session service, loaded apart from the one on the test classpath. */
    private static Object transformedService() throws Exception {
        final Map<String, byte[]> classes = new LinkedHashMap<>();
        classes.put(TARGET, transform(TARGET));

        return loaderFor(classes).loadClass(TARGET).getDeclaredConstructor().newInstance();
    }

    /**
     * The same, for the arrangement from 1.20.2 on.
     *
     * <p>The implementation is loaded alongside the interface rather than shared with the test, so
     * that it inherits the patched default method rather than the one on the test classpath.
     */
    private static Object transformedInterfaceService() throws Exception {
        final Map<String, byte[]> classes = new LinkedHashMap<>();
        classes.put(INTERFACE_TARGET, transform(INTERFACE_TARGET));
        classes.put(INTERFACE_IMPLEMENTATION, readBytes(resourceName(INTERFACE_IMPLEMENTATION)));

        return loaderFor(classes)
                .loadClass(INTERFACE_IMPLEMENTATION)
                .getDeclaredConstructor()
                .newInstance();
    }

    private static byte[] transform(String className) throws Exception {
        final ClassReader reader = new ClassReader(readBytes(resourceName(className)));
        final ClassWriter writer = new ClassWriter(reader, ClassWriter.COMPUTE_MAXS);
        assertTrue(
                new SessionServiceTransformer().transform(reader, writer),
                "the transformer should have applied to " + className);
        return writer.toByteArray();
    }

    /** A loader that owns the given classes and shares everything else with the test. */
    private static ClassLoader loaderFor(Map<String, byte[]> classes) {
        return new ClassLoader(SkinFallbackTest.class.getClassLoader()) {
            @Override
            protected Class<?> loadClass(String name, boolean resolve) throws ClassNotFoundException {
                // Everything else — the profile, the texture classes — has to stay
                // shared with the test, or the results would not be comparable.
                final byte[] own = classes.get(name);
                if (own == null) {
                    return super.loadClass(name, resolve);
                }

                Class<?> loaded = findLoadedClass(name);
                if (loaded == null) {
                    loaded = defineClass(name, own, 0, own.length);
                }
                if (resolve) {
                    resolveClass(loaded);
                }
                return loaded;
            }
        };
    }

    private static String resourceName(String className) {
        return className.replace('.', '/') + ".class";
    }

    private static byte[] readBytes(String resource) throws IOException {
        try (InputStream stream = SkinFallbackTest.class.getClassLoader().getResourceAsStream(resource)) {
            assertNotNull(stream, "missing " + resource);
            final ByteArrayOutputStream out = new ByteArrayOutputStream();
            final byte[] buffer = new byte[8192];
            int read;
            while ((read = stream.read(buffer)) != -1) {
                out.write(buffer, 0, read);
            }
            return out.toByteArray();
        }
    }

    /**
     * Answers every request the same way, and remembers what was asked for.
     *
     * <p>A null body stands for a skin system that has never heard of anyone.
     */
    private static HttpServer serve(List<String> seen, String payload) throws IOException {
        final HttpServer source = HttpServer.create(new InetSocketAddress("127.0.0.1", 0), 0);
        final byte[] body = payload == null ? null : payload.getBytes(Charset.forName("UTF-8"));
        source.createContext("/", exchange -> {
            try {
                seen.add(exchange.getRequestURI().getPath());
                if (body == null) {
                    exchange.sendResponseHeaders(204, -1);
                    return;
                }
                exchange.getResponseHeaders().set("Content-Type", "application/json");
                exchange.sendResponseHeaders(200, body.length);
                try (OutputStream out = exchange.getResponseBody()) {
                    out.write(body);
                }
            } finally {
                exchange.close();
            }
        });
        source.start();
        return source;
    }
}

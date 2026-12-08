package com.modrinth.theseus.agent.skins;

import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.FutureTask;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.ThreadPoolExecutor;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;

/**
 * Looks a player's textures up by name, for players the server did not supply any for.
 *
 * <p>Servers running in offline mode hand out profiles with no {@code textures} property at all, so
 * every player renders as Steve no matter whose account they are on. The launcher points this at a
 * skin system that answers by name — Ely.by by default, which serves its own users' skins — with
 * Mojang itself behind it for the licensed players Ely.by has never heard of.
 *
 * <p>Disabled unless the launcher sets {@code noctrinth.skins.source}. Its value is a list
 * separated by commas: the base URL of anything serving {@code /textures/{name}}, the word
 * {@code mojang} for Mojang's own name lookup, {@code littleskin}, or the name of a cape service: {@code optifine},
 * {@code labymod}, {@code minecraftcapes}, {@code skinmc}. The first one that has heard of the player wins,
 * which is how a private skin server can sit in front of the public one — but they are all asked
 * at once rather than in turn, because the game does not wait for ever and the player who needs
 * the source at the end of the list is the one who would never be reached in time. See {@link
 * #PER_SOURCE_WAIT_MS}.
 */
public final class SkinSource {
    private static final String SOURCE_PROPERTY = "noctrinth.skins.source";
    private static final String LOCAL_PROPERTY = "noctrinth.skins.local";
    private static final String CACHE_PROPERTY = "noctrinth.skins.cache";
    private static final String DEBUG_PROPERTY = "modrinth.debugAgent";

    /** Minecraft's own limit on how long a name can be. */
    private static final int MAX_NAME_LENGTH = 16;

    /**
     * How long an answer is current for.
     *
     * <p>Short, because changing a skin and rejoining to see it is how everyone does it, and an
     * answer older than that is the only thing standing in the way. Going stale is not the same as
     * being useless, though — see {@link #KEEP_MS}.
     */
    private static final long FRESH_MS = 15 * 1000L;

    /**
     * The same, for a name nothing had a skin for.
     *
     * <p>Longer: whoever this is has no skin anywhere right now, and the lookup that found nothing
     * is the expensive one to repeat.
     */
    private static final long FRESH_MISS_MS = 60 * 1000L;

    /**
     * How soon a lookup that did not hear from every source is tried again.
     *
     * <p>Short: a source that hung or failed for a moment is the usual reason, and the player is
     * on screen without their skin until it is.
     */
    private static final long RETRY_MS = 5 * 1000L;

    /**
     * How long a stale answer is still worth handing over.
     *
     * <p>The game asks when a player comes into view, and it asks on the thread that is waiting to
     * draw them — two threads for the whole game on the older versions. Making it wait on the
     * network is what puts Steve on screen for a second every time somebody walks back into
     * render distance, or every time a death drops the world and every player in it. So anything
     * remembered is handed over at once and looked at again behind the game's back: the skin on
     * screen is at worst one sighting out of date, and there is no pause before it appears.
     */
    private static final long KEEP_MS = 30 * 60 * 1000L;

    /**
     * The longest the game is ever made to wait on a name nothing is known about.
     *
     * <p>Each source has its own timeouts, and a bad minute on the network can put them end to end:
     * a source that will not connect, then one that will not answer, is ten seconds of a frozen
     * frame on the older versions. Past this the lookup is left running on its own and the player
     * is Steve for one sighting — by the next one the answer is in.
     */
    private static final long FIRST_WAIT_MS = 5 * 1000L;

    /**
     * The longest any one source is waited on before the answer of the one after it will do.
     *
     * <p>Preferring an earlier source cannot mean waiting on it without end: a skin system that
     * proxies Mojang for the players it does not have of its own answers for a licensed player
     * most of the time and hangs or fails the rest of it, and every second of that is spent
     * against {@link #FIRST_WAIT_MS}. Past this, whoever else has answered is the answer, and the
     * slow one is still remembered for the sighting after this.
     */
    private static final long PER_SOURCE_WAIT_MS = 3 * 1000L;

    /**
     * The longest a source is given once nobody else has answered either.
     *
     * <p>Reached only when the quick pass over them all came back with nothing, and by then
     * whoever asked has their answer — an empty one — and is not waiting on this. What it is for is
     * the remembering: a source that was merely slow still gets to say what it knows, and the next
     * time this player is looked at the answer is already in. Long enough for any source to have
     * hit a timeout of its own; it is not a substitute for one.
     */
    private static final long LATE_WAIT_MS = 20 * 1000L;

    /**
     * How long a source that could not be reached is left out of the next lookups.
     *
     * <p>Only ever when somebody else can answer, and only for a source that is down: one that
     * failed a single name is still asked about the next. See {@link Http}. A source that is down stays down for longer than
     * one player walks into view, and asking it again for every one of them costs a connection and
     * a wait each time — while the source that could have answered is the one being kept waiting.
     */
    private static final long UNHEALTHY_MS = 60 * 1000L;

    /** A bound on the cache, so a busy server cannot grow it without end. */
    private static final int MAX_CACHED_NAMES = 512;

    /**
     * How old an answer written to disk may be and still be worth reading back.
     *
     * <p>Generous, because reading one is what makes the first sighting of a session instant, and
     * it is only ever handed over as something to look at again — never as the last word.
     */
    private static final long DISK_TTL_MS = 24 * 60 * 60 * 1000L;

    /** How often the file on disk is rewritten while the game is running. */
    private static final long SAVE_EVERY_MS = 60 * 1000L;

    private static final List<Source> SOURCES = parseSources(System.getProperty(SOURCE_PROPERTY));
    private static final boolean DEBUG = Boolean.getBoolean(DEBUG_PROPERTY);

    private static final Map<String, CachedTextures> CACHE = new ConcurrentHashMap<>();

    /** Sources that have just failed, and until when they are left alone. */
    private static final Map<Source, Long> UNHEALTHY_UNTIL = new ConcurrentHashMap<>();

    /** Names a refresh is already running for, so a crowd cannot ask twice over. */
    private static final Set<String> IN_FLIGHT = ConcurrentHashMap.newKeySet();

    /**
     * Where the looking-again happens.
     *
     * <p>Daemon threads, because none of this is worth holding the game open at the end; a bounded
     * queue and a silent discard, because a refresh that cannot be run right now is one the next
     * sighting will ask for again anyway.
     */
    private static final ExecutorService REFRESHERS = workers(8, "noctrinth-skins");

    /**
     * Where the sources are asked, kept apart from the looking-again above.
     *
     * <p>A lookup waits on the sources it started, so running both on the same threads would have
     * a queue full of lookups waiting for the sources behind them in it. Everything here is a
     * socket waiting for an answer, which is why there can be a good few of them.
     */
    private static final ExecutorService LOOKUPS = workers(16, "noctrinth-skins-source");

    private static ExecutorService workers(int count, String name) {
        final ThreadPoolExecutor executor =
                new ThreadPoolExecutor(count, count, 30L, TimeUnit.SECONDS, new LinkedBlockingQueue<>(64), runnable -> {
                    final Thread thread = new Thread(runnable, name);
                    thread.setDaemon(true);
                    return thread;
                });
        executor.allowCoreThreadTimeOut(true);
        return executor;
    }

    /** When the file on disk was last written, and whether it is behind what is in memory. */
    private static volatile long lastSaved;

    private static volatile boolean dirty;

    static {
        restore();
        if (cacheFile() != null) {
            Runtime.getRuntime().addShutdownHook(new Thread(SkinSource::save, "noctrinth-skins-save"));
        }
    }

    private SkinSource() {}

    public static boolean isEnabled() {
        return !SOURCES.isEmpty();
    }

    /** Somewhere textures can be asked for by name. */
    interface Source {
        /** What this source has for the name, or an empty map if it has never heard of them. */
        Map<String, Texture> textures(String username) throws Exception;

        default Map<String, Texture> textures(String username, UUID id) throws Exception {
            return id == null ? textures(username) : Collections.emptyMap();
        }
    }

    /**
     * The textures the skin system has for this name, keyed by {@code SKIN} / {@code CAPE}.
     *
     * <p>Never throws and never returns null: a name we cannot resolve, for any reason, is an empty
     * map and the caller leaves the profile as it was.
     */
    public static Map<String, Texture> lookup(String username) {
        return lookup(username, null, false);
    }

    static Map<String, Texture> lookup(String username, UUID id) {
        return lookup(username, id, false);
    }

    /**
     * The same, for a caller that is off the game's main thread and can wait for the whole
     * answer.
     *
     * <p>The quick answer is what the sources had between them after a few seconds, and an empty
     * one there often only means the skin system was slow. Handed to the game, that empty answer
     * is final: it draws the default skin its UUID picks and keeps it for the session, and the
     * real skin, arriving a moment later, only shows after a rejoin. So a caller that can wait
     * gets the late answer instead of an empty early one.
     */
    public static Map<String, Texture> lookupPatiently(String username) {
        return lookup(username, null, true);
    }

    static Map<String, Texture> lookupPatiently(String username, UUID id) {
        return lookup(username, id, true);
    }

    private static Map<String, Texture> lookup(String username, UUID id, boolean patient) {
        if (SOURCES.isEmpty() || !isPlausibleName(username)) {
            return Collections.emptyMap();
        }

        final UUID offlineId = UUID.nameUUIDFromBytes(("OfflinePlayer:" + username).getBytes(StandardCharsets.UTF_8));
        final String key = id == null || id.equals(offlineId) ? username : username + '/' + id;
        final long now = System.currentTimeMillis();
        final CachedTextures cached = CACHE.get(key);
        if (cached != null && cached.usableUntil > now) {
            final boolean stale = cached.freshUntil <= now;
            // An empty answer that is due another look is not worth handing over
            // to someone who can wait for that look instead.
            if (!(patient && stale && !cached.textures.containsKey("SKIN"))) {
                if (stale) {
                    // Old enough to be worth another look, not old enough to make
                    // anyone wait for it.
                    refreshLater(key);
                }
                return cached.textures;
            }
        }

        return fetchWithin(key, patient);
    }

    /**
     * Asks about a name nobody has asked about before, without letting the game wait for ever.
     *
     * <p>The work runs on this class's own threads rather than the caller's, so that giving up on
     * it is possible at all: what is abandoned here still finishes, and is still written down.
     */
    private static Map<String, Texture> fetchWithin(String username, boolean patient) {
        final CompletableFuture<Map<String, Texture>> first = new CompletableFuture<>();
        final CompletableFuture<Map<String, Texture>> whole = new CompletableFuture<>();
        final Runnable work = () -> {
            try {
                whole.complete(fetch(username, first));
            } finally {
                first.complete(Collections.<String, Texture>emptyMap());
                whole.complete(Collections.<String, Texture>emptyMap());
            }
        };
        try {
            REFRESHERS.execute(work);
        } catch (java.util.concurrent.RejectedExecutionException rejected) {
            return Collections.emptyMap();
        }

        try {
            final Map<String, Texture> quick = first.get(FIRST_WAIT_MS, TimeUnit.MILLISECONDS);
            if (!patient || quick.containsKey("SKIN")) {
                return quick;
            }
        } catch (TimeoutException slow) {
            debug("Gave up waiting on " + username + " for a quick answer; the lookup is still going");
        } catch (Throwable t) {
            debug("Failed to look up " + username + ": " + t);
        }
        if (!patient) {
            return Collections.emptyMap();
        }

        try {
            return whole.get(LATE_WAIT_MS, TimeUnit.MILLISECONDS);
        } catch (TimeoutException slow) {
            debug("Gave up waiting on " + username + "; the lookup is still going");
        } catch (Throwable t) {
            debug("Failed to look up " + username + ": " + t);
        }
        return Collections.emptyMap();
    }

    /**
     * Looks a name up before anything asks about it.
     *
     * <p>The launcher names the player who is signing in, and their own skin is the one the game
     * wants first and most visibly — their arm is on screen the moment they spawn. Warming it here
     * means that first sighting is not the one that has to wait.
     */
    public static void prefetch(String username) {
        if (SOURCES.isEmpty() || !isPlausibleName(username)) {
            return;
        }

        refreshLater(username);
    }

    /** Asks every source at once, and remembers what the first one to know answered. */
    private static Map<String, Texture> fetch(String username) {
        return fetch(username, null);
    }

    /**
     * The same, handing whoever is waiting to draw this player what has arrived quickly.
     *
     * <p>{@code first} is completed with what the sources had between them after {@link
     * #PER_SOURCE_WAIT_MS}, and the lookup then carries on for what was only slow. Waiting for that
     * too is what used to put everyone on screen as Steve for their first sighting: with a cape
     * service or two in the list, something is always still on its way when the game gives up.
     */
    private static Map<String, Texture> fetch(String username, CompletableFuture<Map<String, Texture>> first) {
        final List<Source> asked = healthy();
        final List<FutureTask<Map<String, Texture>>> answers = new ArrayList<>(asked.size());

        for (final Source source : asked) {
            final FutureTask<Map<String, Texture>> answer = new FutureTask<>(() -> ask(source, username));
            answers.add(answer);

            try {
                LOOKUPS.execute(answer);
            } catch (java.util.concurrent.RejectedExecutionException rejected) {
                answer.cancel(false);
            }
        }

        if (first != null) {
            final boolean[] quickIncomplete = {false};
            final Map<String, Texture> quick =
                    collect(username, asked, answers, System.currentTimeMillis() + PER_SOURCE_WAIT_MS, quickIncomplete);
            if (quick.containsKey("SKIN") || (!quick.isEmpty() && !quickIncomplete[0])) {
                store(username, quick, System.currentTimeMillis(), !quickIncomplete[0]);
            }
            first.complete(quick);
        }

        // Then patiently, for what was only slow, and that is what is
        // remembered: it has heard from every source that answered at all, in
        // the order they were listed, so it is never worse than the quick one.
        final boolean[] incomplete = {false};
        final Map<String, Texture> textures =
                collect(username, asked, answers, System.currentTimeMillis() + LATE_WAIT_MS, incomplete);

        store(username, textures, System.currentTimeMillis(), !incomplete[0]);
        return textures;
    }

    /**
     * What the sources have between them, waiting for none of them past {@code deadline}.
     *
     * <p>Taken a texture at a time rather than an answer at a time. A player's skin and their cape
     * do not have to come from the same place, and often cannot: a cape service knows nothing about
     * skins, so a whole-answer rule would either hide it behind whoever answered first or let it
     * replace the skin with nothing. Each kind goes to the first source listed that has it, which
     * keeps the meaning the order always had — a skin server put in front of another still speaks
     * for a player they both know — and lets a source that only knows capes take part at all.
     *
     * <p>Asked in the order they were listed however they finish. {@code incomplete} is set when a
     * source failed or had not answered by the deadline, so that nothing here is mistaken for the
     * player having no skin.
     */
    private static Map<String, Texture> collect(
            String username,
            List<Source> asked,
            List<FutureTask<Map<String, Texture>>> answers,
            long deadline,
            boolean[] incomplete) {
        final Map<String, Texture> merged = new LinkedHashMap<>();

        for (int i = 0; i < answers.size(); i++) {
            Map<String, Texture> answer = Collections.emptyMap();
            try {
                final long wait = Math.max(0L, deadline - System.currentTimeMillis());
                final Map<String, Texture> said = answers.get(i).get(wait, TimeUnit.MILLISECONDS);
                if (said == null) {
                    incomplete[0] = true;
                } else {
                    answer = said;
                }
            } catch (TimeoutException slow) {
                // Left running. Being slow is not being wrong, so this is not
                // held against the source: only a failure is.
                incomplete[0] = true;
                debug("Gave up waiting on " + asked.get(i) + " for " + username);
            } catch (Throwable t) {
                incomplete[0] = true;
                debug("Failed to look up " + username + " at " + asked.get(i) + ": " + t);
            }

            for (final Map.Entry<String, Texture> texture : answer.entrySet()) {
                // Absent rather than replaced: the first source listed that has
                // this kind is the one that keeps it.
                if (!merged.containsKey(texture.getKey())) {
                    merged.put(texture.getKey(), texture.getValue());
                }
            }
        }

        return merged.isEmpty() ? Collections.emptyMap() : Collections.unmodifiableMap(merged);
    }

    /**
     * What one source has for a name: empty when it has never heard of them, null when it could not
     * say. The two are not the same answer — see {@link #store}.
     */
    static Map<String, Texture> ask(Source source, String username) {
        try {
            final int separator = username.indexOf('/');
            return separator < 0
                    ? source.textures(username)
                    : source.textures(
                            username.substring(0, separator), UUID.fromString(username.substring(separator + 1)));
        } catch (Http.RateLimited busy) {
            // Asked too often rather than unwell. Left alone only for as long
            // as it asked to be, which is usually seconds — being benched for a
            // minute at a time would mean never being asked again while a
            // server is busy enough to have hit the limit in the first place.
            debug("Rate limited by " + source + " for " + username + ": " + busy.getMessage());
            markUnhealthy(source, busy.retryAfterMs);
            return null;
        } catch (Http.Unreachable down) {
            debug("Could not reach " + source + " for " + username + ": " + down.getMessage());
            markUnhealthy(source, UNHEALTHY_MS);
            return null;
        } catch (Throwable t) {
            // A skin is not worth interrupting the game over, whatever went
            // wrong; another source may still know them. Not held against the
            // source either: it answered, only not for this name.
            debug("Failed to look up textures for " + username + " at " + source + ": " + t);
            return null;
        }
    }

    /** The sources worth asking right now, which is all of them unless one is failing. */
    private static List<Source> healthy() {
        final long now = System.currentTimeMillis();
        final List<Source> healthy = new ArrayList<>(SOURCES.size());

        for (final Source source : SOURCES) {
            final Long until = UNHEALTHY_UNTIL.get(source);
            if (until == null || until <= now) {
                healthy.add(source);
            }
        }

        // Nobody is well: ask anyway, since the alternative is answering for
        // nobody at all until one of them recovers unasked.
        return healthy.isEmpty() ? SOURCES : healthy;
    }

    /** Whether a source is being left out of lookups right now. */
    static boolean isBenched(Source source) {
        final Long until = UNHEALTHY_UNTIL.get(source);
        return until != null && until > System.currentTimeMillis();
    }

    private static void markUnhealthy(Source source, long forMs) {
        UNHEALTHY_UNTIL.put(source, System.currentTimeMillis() + forMs);
    }

    private static void refreshLater(String username) {
        if (!IN_FLIGHT.add(username)) {
            // Somebody is already on it.
            return;
        }

        try {
            REFRESHERS.execute(() -> {
                try {
                    fetch(username);
                    // On this thread rather than the game's, and rarely: whoever
                    // else is asking is waiting to draw somebody.
                    if (dirty && System.currentTimeMillis() - lastSaved > SAVE_EVERY_MS) {
                        save();
                    }
                } finally {
                    IN_FLIGHT.remove(username);
                }
            });
        } catch (Throwable t) {
            IN_FLIGHT.remove(username);
            debug("Could not look " + username + " up in the background: " + t);
        }
    }

    /**
     * Reads the {@code {"SKIN": {"url": ..., "metadata": {...}}}} shape Mojang's own profile
     * endpoint uses, which the skin systems answering by name mirror.
     */
    static Map<String, Texture> readTextures(JsonElement payload) {
        if (payload == null || !payload.isJsonObject()) {
            return Collections.emptyMap();
        }

        final Map<String, Texture> textures = new LinkedHashMap<>();
        for (final Map.Entry<String, JsonElement> entry :
                payload.getAsJsonObject().entrySet()) {
            if (!entry.getValue().isJsonObject()) {
                continue;
            }

            final JsonObject texture = entry.getValue().getAsJsonObject();
            final JsonElement url = texture.get("url");
            if (url == null || !url.isJsonPrimitive()) {
                continue;
            }

            final Map<String, String> metadata = new LinkedHashMap<>();
            final JsonElement rawMetadata = texture.get("metadata");
            if (rawMetadata != null && rawMetadata.isJsonObject()) {
                for (final Map.Entry<String, JsonElement> meta :
                        rawMetadata.getAsJsonObject().entrySet()) {
                    if (meta.getValue().isJsonPrimitive()) {
                        metadata.put(meta.getKey(), meta.getValue().getAsString());
                    }
                }
            }

            textures.put(entry.getKey().toUpperCase(Locale.ROOT), new Texture(url.getAsString(), metadata));
        }

        return textures;
    }

    /**
     * Remembers what a lookup found.
     *
     * <p>A lookup that did not hear from every source is not the last word. What it found is put
     * over what was known before rather than in its place, so a skin server that hangs for a moment
     * cannot take a player's skin away, and a player nobody could answer for is looked at again in
     * {@link #RETRY_MS} rather than being Steve for a minute.
     */
    static void store(String username, Map<String, Texture> found, long now, boolean complete) {
        Map<String, Texture> textures = found;
        if (!complete) {
            final CachedTextures known = CACHE.get(username);
            if (known != null && !known.textures.isEmpty()) {
                final Map<String, Texture> merged = new LinkedHashMap<>(known.textures);
                merged.putAll(found);
                textures = Collections.unmodifiableMap(merged);
            }
        }

        if (CACHE.size() >= MAX_CACHED_NAMES) {
            CACHE.values().removeIf(entry -> entry.usableUntil <= now);
            if (CACHE.size() >= MAX_CACHED_NAMES) {
                CACHE.clear();
            }
        }

        CACHE.put(username, new CachedTextures(textures, now, now + freshFor(textures, complete), now + KEEP_MS));

        if (!textures.isEmpty()) {
            dirty = true;
        }
    }

    /** What is remembered for a name right now, or null. */
    static Map<String, Texture> remembered(String username) {
        final CachedTextures cached = CACHE.get(username);
        return cached == null ? null : cached.textures;
    }

    private static long freshFor(Map<String, Texture> textures, boolean complete) {
        if (!complete) {
            return textures.isEmpty() ? RETRY_MS : Math.min(FRESH_MS, RETRY_MS * 3);
        }
        return textures.isEmpty() ? FRESH_MISS_MS : FRESH_MS;
    }

    private static Path cacheFile() {
        final String configured = System.getProperty(CACHE_PROPERTY);
        return configured == null || configured.trim().isEmpty() ? null : Paths.get(configured.trim());
    }

    /**
     * Reads back what the last run knew.
     *
     * <p>Everything read is stale on arrival, by design: it goes on screen the moment somebody is
     * looked at and is checked again behind the game's back. That is the difference between a
     * session that starts with everyone as Steve for a second and one that does not.
     */
    private static void restore() {
        final Path file = cacheFile();
        if (file == null) {
            return;
        }

        try {
            if (!Files.isRegularFile(file)) {
                return;
            }

            final JsonElement root =
                    JsonParser.parseString(new String(Files.readAllBytes(file), StandardCharsets.UTF_8));
            if (root == null || !root.isJsonObject()) {
                return;
            }

            final long now = System.currentTimeMillis();
            for (final Map.Entry<String, JsonElement> entry :
                    root.getAsJsonObject().entrySet()) {
                if (!entry.getValue().isJsonObject()) {
                    continue;
                }

                final JsonObject remembered = entry.getValue().getAsJsonObject();
                final JsonElement savedAt = remembered.get("savedAt");
                if (savedAt == null || !savedAt.isJsonPrimitive() || now - savedAt.getAsLong() > DISK_TTL_MS) {
                    continue;
                }

                final Map<String, Texture> textures = readTextures(remembered.get("textures"));
                if (!textures.isEmpty()) {
                    CACHE.put(entry.getKey(), new CachedTextures(textures, savedAt.getAsLong(), 0L, now + KEEP_MS));
                }
            }

            debug("Remembered " + CACHE.size() + " skins from the last run");
        } catch (Throwable t) {
            debug("Could not read back what was remembered: " + t);
        }
    }

    /** Writes what is worth remembering, whole, over what was there. */
    private static synchronized void save() {
        final Path file = cacheFile();
        if (file == null) {
            return;
        }

        try {
            final JsonObject root = new JsonObject();
            for (final Map.Entry<String, CachedTextures> entry : CACHE.entrySet()) {
                // A name nothing had a skin for is not worth carrying over: it
                // costs a lookup either way, and it may not be true tomorrow.
                if (entry.getValue().textures.isEmpty()) {
                    continue;
                }

                final JsonObject remembered = new JsonObject();
                remembered.addProperty("savedAt", entry.getValue().savedAt);
                remembered.add("textures", asJson(entry.getValue().textures));
                root.add(entry.getKey(), remembered);
            }

            final Path parent = file.getParent();
            if (parent != null) {
                Files.createDirectories(parent);
            }

            // Through a temporary file, so a game that dies mid-write leaves the
            // last good one behind rather than half of this one.
            final Path partial = file.resolveSibling(file.getFileName() + ".part");
            Files.write(partial, root.toString().getBytes(StandardCharsets.UTF_8));
            Files.move(partial, file, StandardCopyOption.REPLACE_EXISTING);

            lastSaved = System.currentTimeMillis();
            dirty = false;
        } catch (Throwable t) {
            debug("Could not write down what was looked up: " + t);
        }
    }

    /** The same shape that is read back, and the one the skin systems answer in. */
    private static JsonObject asJson(Map<String, Texture> textures) {
        final JsonObject json = new JsonObject();
        for (final Map.Entry<String, Texture> entry : textures.entrySet()) {
            final JsonObject texture = new JsonObject();
            texture.addProperty("url", entry.getValue().url);

            if (!entry.getValue().metadata.isEmpty()) {
                final JsonObject metadata = new JsonObject();
                for (final Map.Entry<String, String> value :
                        entry.getValue().metadata.entrySet()) {
                    metadata.addProperty(value.getKey(), value.getValue());
                }
                texture.add("metadata", metadata);
            }

            json.add(entry.getKey(), texture);
        }

        return json;
    }

    /**
     * Whether this is worth spending a request on.
     *
     * <p>Anything a server can hand out fits. Mojang's own names are letters, digits and
     * underscores, but an offline server hands out whatever it was given and account systems of
     * their own are looser — Ely.by allows a dash, among others — so the only names turned away
     * here are the ones that could not be asked about safely: empty, over-long, or carrying a path
     * separator or a control character.
     */
    private static boolean isPlausibleName(String username) {
        if (username == null || username.isEmpty() || username.length() > MAX_NAME_LENGTH) {
            return false;
        }

        for (int i = 0; i < username.length(); i++) {
            final char c = username.charAt(i);
            if (c < ' ' || c == 127 || c == '/' || c == '\\' || Character.isWhitespace(c)) {
                return false;
            }
        }

        return true;
    }

    /**
     * Reads the sources out of what the launcher passed, in the order it listed them.
     *
     * <p>The folder of skins put there by hand comes before all of them, so that dropping a file
     * in it settles the matter for that player whatever any skin system has to say.
     */
    static List<Source> parseSources(String configured) {
        final List<Source> sources = new ArrayList<>();

        final String local = System.getProperty(LOCAL_PROPERTY);
        if (local != null && !local.trim().isEmpty()) {
            sources.add(new LocalSource(Paths.get(local.trim())));
        }

        if (configured == null || configured.trim().isEmpty()) {
            return Collections.unmodifiableList(sources);
        }

        for (String entry : configured.split(",")) {
            entry = entry.trim();
            while (entry.endsWith("/")) {
                entry = entry.substring(0, entry.length() - 1);
            }

            if (entry.isEmpty()) {
                continue;
            }

            if (MojangSource.NAME.equalsIgnoreCase(entry)) {
                sources.add(new MojangSource());
            } else if (OptiFineCapeSource.NAME.equalsIgnoreCase(entry)) {
                // Kept beside the cache rather than among the skins put there by
                // hand: these are fetched and converted, and nobody chose them.
                sources.add(new OptiFineCapeSource(convertedTexturesDir()));
            } else if (CustomSkinApiSource.named(entry) != null) {
                sources.add(CustomSkinApiSource.named(entry));
            } else if (CapeServiceSource.named(entry, convertedTexturesDir()) != null) {
                sources.add(CapeServiceSource.named(entry, convertedTexturesDir()));
            } else {
                sources.add(new SkinSystemSource(entry));
            }
        }

        return Collections.unmodifiableList(sources);
    }

    /** Where textures this agent had to redraw before the game could read them are kept. */
    private static Path convertedTexturesDir() {
        final String cache = System.getProperty(CACHE_PROPERTY);
        final Path beside = cache == null || cache.trim().isEmpty()
                ? Paths.get(System.getProperty("java.io.tmpdir"), "noctrinth-skins")
                : Paths.get(cache.trim()).toAbsolutePath().getParent();

        return (beside == null ? Paths.get(".") : beside).resolve("converted-textures");
    }

    static void debug(String message) {
        if (DEBUG) {
            System.out.println("[noctrinth-skins] " + message);
        }
    }

    /** One texture as the skin system describes it. */
    public static final class Texture {
        public final String url;
        public final Map<String, String> metadata;

        Texture(String url, Map<String, String> metadata) {
            this.url = url;
            this.metadata = metadata;
        }
    }

    private static final class CachedTextures {
        final Map<String, Texture> textures;

        /** When this was looked up, which is what goes on disk and ages it there. */
        final long savedAt;

        /** Until when this is the answer, and until when it is still an answer. */
        final long freshUntil;

        final long usableUntil;

        CachedTextures(Map<String, Texture> textures, long savedAt, long freshUntil, long usableUntil) {
            this.textures = textures;
            this.savedAt = savedAt;
            this.freshUntil = freshUntil;
            this.usableUntil = usableUntil;
        }
    }
}

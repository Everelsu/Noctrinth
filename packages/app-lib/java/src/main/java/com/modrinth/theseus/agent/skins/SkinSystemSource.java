package com.modrinth.theseus.agent.skins;

import com.google.gson.JsonElement;
import java.util.Collections;
import java.util.Map;
import java.util.UUID;

/**
 * A skin system that answers by name at {@code /textures/{name}} — the convention Ely.by's
 * {@code skinsystem} serves and the one anybody hosting their own tends to follow.
 */
final class SkinSystemSource implements SkinSource.Source {
    private final String baseUrl;

    SkinSystemSource(String baseUrl) {
        this.baseUrl = baseUrl;
    }

    @Override
    public Map<String, SkinSource.Texture> textures(String username) throws Exception {
        final JsonElement payload = Http.getJson(baseUrl + "/textures/" + Http.encode(username));
        return SkinSource.readTextures(payload);
    }

    @Override
    public Map<String, SkinSource.Texture> textures(String username, UUID id) throws Exception {
        if ("https://skinsystem.ely.by".equalsIgnoreCase(baseUrl)) {
            return MojangSource.texturesForProfile(
                    "https://authserver.ely.by/session/profile/", MojangSource.compactId(id));
        }
        return Collections.emptyMap();
    }

    @Override
    public String toString() {
        return baseUrl;
    }
}

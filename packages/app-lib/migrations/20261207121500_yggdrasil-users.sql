CREATE TABLE yggdrasil_users (
    account_id TEXT NOT NULL PRIMARY KEY,
    api_root TEXT NOT NULL,
    server_name TEXT NOT NULL,
    metadata TEXT NOT NULL,
    profile_id TEXT NOT NULL,
    profile_name TEXT NOT NULL,
    access_token TEXT NOT NULL,
    client_token TEXT NOT NULL,
    active BOOLEAN NOT NULL DEFAULT FALSE,
    UNIQUE (api_root, profile_id)
);

CREATE UNIQUE INDEX yggdrasil_one_active_user
    ON yggdrasil_users (active) WHERE active = TRUE;

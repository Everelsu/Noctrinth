DROP TRIGGER IF EXISTS custom_minecraft_skins_user_uuid_insert_check;
DROP TRIGGER IF EXISTS custom_minecraft_skins_user_uuid_update_check;

CREATE TRIGGER custom_minecraft_skins_user_uuid_insert_check
    BEFORE INSERT ON custom_minecraft_skins FOR EACH ROW
    BEGIN
        SELECT CASE WHEN NOT EXISTS (
            SELECT 1 FROM minecraft_users WHERE uuid = NEW.minecraft_user_uuid
        ) AND NOT EXISTS (
            SELECT 1 FROM yggdrasil_users WHERE account_id = NEW.minecraft_user_uuid
        ) THEN RAISE(ABORT, 'Cannot add a custom skin for an unknown Minecraft user UUID') END;
    END;

CREATE TRIGGER custom_minecraft_skins_user_uuid_update_check
    BEFORE UPDATE ON custom_minecraft_skins FOR EACH ROW
    BEGIN
        SELECT CASE WHEN NOT EXISTS (
            SELECT 1 FROM minecraft_users WHERE uuid = NEW.minecraft_user_uuid
        ) AND NOT EXISTS (
            SELECT 1 FROM yggdrasil_users WHERE account_id = NEW.minecraft_user_uuid
        ) THEN RAISE(ABORT, 'Cannot change a custom skin to refer to an unknown Minecraft user UUID') END;
    END;

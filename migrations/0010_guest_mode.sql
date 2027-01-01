-- Mode invité : le site doit etre consultable sans compte (catalogue,
-- fiche d'une video, lecture, rejoindre un salon). Plutot que d'inventer
-- une identite anonyme parallele - qui aurait du traverser le WebSocket,
-- le chat, les messages et la proprietaire d'un salon, avec un risque de
-- casser la synchro existante - un invite est un utilisateur normal
-- marque `is_guest` : aucun email reel, aucun mot de passe utilisable,
-- purgeable sans trace une fois inactif.
ALTER TABLE users ADD COLUMN is_guest BOOLEAN NOT NULL DEFAULT false;

-- Purge des invites inactifs : le predicat porte sur created_at.
CREATE INDEX idx_users_guest_created ON users (created_at) WHERE is_guest;

-- Position de lecture, pour "reprendre ou j'en etais" sur un compte.
-- Table separee de watch_history : l'historique repond a "quelles videos
-- cet utilisateur a vues" (alimente les recommandations) et doit exister
-- meme sans position ; ici on ne stocke qu'une avancee de lecture.
CREATE TABLE playback_progress (
    user_id BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    provider VARCHAR(16) NOT NULL,
    media_id VARCHAR(100) NOT NULL,
    position_seconds INT NOT NULL,
    duration_seconds INT,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, provider, media_id)
);

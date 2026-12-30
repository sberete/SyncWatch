-- Who has been in which room. Until now a room's membership only existed
-- in the server's memory (see ws::registry), so the REST routes could not
-- tell a member from a stranger holding the 6-digit code: any account
-- could read a room's chat history by trying codes. This table makes
-- membership durable, so the history is only served to people who
-- actually joined.
CREATE TABLE room_members (
    room_id BIGINT NOT NULL REFERENCES rooms(id) ON DELETE CASCADE,
    user_id BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    joined_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (room_id, user_id)
);

CREATE INDEX idx_room_members_user_id ON room_members(user_id);

-- Service account the film bot ("CinéBot") writes its chat messages with.
-- The password hash is deliberately not a valid Argon2 hash: verifying any
-- password against it fails, so the account can never be logged into. It
-- exists only to satisfy messages.sender_id and give the bot a username.
INSERT INTO users (username, email, password_hash)
VALUES ('cinebot', 'cinebot@syncwatch.local', 'no-login')
ON CONFLICT (username) DO NOTHING;

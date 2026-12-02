-- Compatible with the tables created by Liquibase 001 and 002.
CREATE TABLE IF NOT EXISTS users (
    id BIGSERIAL PRIMARY KEY,
    username VARCHAR(64) NOT NULL UNIQUE,
    password_hash VARCHAR(255) NOT NULL,
    role VARCHAR(255) NOT NULL,
    enabled BOOLEAN NOT NULL DEFAULT TRUE
);

CREATE TABLE IF NOT EXISTS cards (
    id BIGSERIAL PRIMARY KEY,
    card_number_enc VARCHAR(256) NOT NULL UNIQUE,
    last4 VARCHAR(4) NOT NULL,
    owner_id BIGINT NOT NULL REFERENCES users(id),
    expiry_month INTEGER NOT NULL,
    expiry_year INTEGER NOT NULL,
    status VARCHAR(16) NOT NULL DEFAULT 'ACTIVE',
    balance NUMERIC(15,2) NOT NULL DEFAULT 0 CHECK (balance >= 0)
);

ALTER TABLE cards ADD COLUMN IF NOT EXISTS version BIGINT NOT NULL DEFAULT 0;

CREATE INDEX IF NOT EXISTS cards_owner_id_id ON cards(owner_id, id);

CREATE TABLE IF NOT EXISTS transfers (
    id BIGSERIAL PRIMARY KEY,
    from_card_id BIGINT REFERENCES cards(id),
    to_card_id BIGINT NOT NULL REFERENCES cards(id),
    amount NUMERIC(19,2) NOT NULL CHECK (amount > 0),
    request_id VARCHAR(64) NOT NULL UNIQUE,
    created_at TIMESTAMP NOT NULL DEFAULT (CURRENT_TIMESTAMP AT TIME ZONE 'UTC')
);

ALTER TABLE transfers ALTER COLUMN from_card_id DROP NOT NULL;

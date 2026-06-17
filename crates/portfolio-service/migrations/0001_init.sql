CREATE EXTENSION IF NOT EXISTS pgcrypto;

CREATE TABLE IF NOT EXISTS users (
    id UUID PRIMARY KEY,
    cash_balance NUMERIC(38, 18) NOT NULL CHECK (cash_balance >= 0)
);

CREATE TABLE IF NOT EXISTS assets (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    symbol TEXT NOT NULL,
    quantity NUMERIC(38, 18) NOT NULL CHECK (quantity >= 0),
    UNIQUE (user_id, symbol)
);

CREATE TABLE IF NOT EXISTS orders (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    symbol TEXT NOT NULL,
    side TEXT NOT NULL CHECK (side IN ('BUY', 'SELL')),
    quantity NUMERIC(38, 18) NOT NULL CHECK (quantity > 0),
    price NUMERIC(38, 18) NOT NULL CHECK (price >= 0),
    status TEXT NOT NULL CHECK (status IN ('FILLED', 'REJECTED')),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_assets_user_id ON assets(user_id);
CREATE INDEX IF NOT EXISTS idx_orders_user_id ON orders(user_id);

INSERT INTO users (id, cash_balance)
VALUES ('00000000-0000-0000-0000-000000000001', 10000.000000000000000000)
ON CONFLICT (id) DO NOTHING;

INSERT INTO assets (user_id, symbol, quantity)
VALUES
    ('00000000-0000-0000-0000-000000000001', 'BTC', 0.250000000000000000),
    ('00000000-0000-0000-0000-000000000001', 'ETH', 2.000000000000000000)
ON CONFLICT (user_id, symbol) DO NOTHING;

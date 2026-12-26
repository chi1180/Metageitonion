CREATE TABLE IF NOT EXISTS engines (
  id           INTEGER PRIMARY KEY,
  name         TEXT NOT NULL,
  path         TEXT NOT NULL,
  usi_name     TEXT,
  usi_author   TEXT,
  option_defs  TEXT,
  options_json TEXT NOT NULL DEFAULT '{}',
  think_mode   TEXT NOT NULL DEFAULT 'movetime',
  think_value  INTEGER NOT NULL DEFAULT 3000,
  created_at   TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS games (
  id            INTEGER PRIMARY KEY,
  engine_id     INTEGER REFERENCES engines(id) ON DELETE SET NULL,
  human_side    TEXT NOT NULL,
  start_sfen    TEXT NOT NULL,
  handicap      TEXT,
  status        TEXT NOT NULL,
  result        TEXT,
  result_reason TEXT,
  started_at    TEXT NOT NULL,
  finished_at   TEXT
);

CREATE TABLE IF NOT EXISTS moves (
  game_id   INTEGER NOT NULL REFERENCES games(id) ON DELETE CASCADE,
  ply       INTEGER NOT NULL,
  usi_move  TEXT NOT NULL,
  eval_cp   INTEGER,
  eval_mate INTEGER,
  depth     INTEGER,
  pv        TEXT,
  PRIMARY KEY (game_id, ply)
);

CREATE TABLE IF NOT EXISTS settings (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_games_started_at ON games(started_at DESC);

CREATE TABLE IF NOT EXISTS traffic (
  day TEXT,
  page TEXT,
  source TEXT,
  views INTEGER NOT NULL,
  PRIMARY KEY (day, page, source)
) WITHOUT ROWID;

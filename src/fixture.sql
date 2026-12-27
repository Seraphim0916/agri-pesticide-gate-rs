-- Fictional register. Percentages use hundredths, intervals use tenths of a day.
CREATE TABLE substances (
    ingredient TEXT PRIMARY KEY,
    policy TEXT NOT NULL CHECK (policy IN ('restricted','banned'))
) STRICT;
CREATE TABLE exceptions (
    ingredient TEXT REFERENCES substances, strength INTEGER, formulation TEXT,
    PRIMARY KEY (ingredient, strength, formulation)
) STRICT;
CREATE TABLE permits (
    id TEXT PRIMARY KEY, status TEXT, expires TEXT, ingredient TEXT REFERENCES substances,
    strength INTEGER, formulation TEXT, field_phi INTEGER, facility_phi INTEGER,
    system TEXT, code TEXT
) STRICT;

INSERT INTO substances VALUES ('Example-A', 'restricted'), ('Example-B', 'banned');
INSERT INTO exceptions VALUES ('Example-A', 300, 'GR'), ('Example-A', 1000, 'GR');
INSERT INTO permits VALUES
 ('DEMO-3', 'active', '2099-12-31', 'Example-A', 300, 'GR', 60, 120, 'IRAC', '4A'),
 ('DEMO-10', 'active', '2099-12-31', 'Example-A', 1000, 'GR', 25, 50, 'FRAC', '11'),
 ('LIQUID', 'active', '2099-12-31', 'Example-A', 4064, 'SC', 60, 120, 'IRAC', '4A'),
 ('LOW-SC', 'active', '2099-12-31', 'Example-A', 300, 'SC', 60, 120, 'IRAC', '4A'),
 ('HIGH-GR', 'active', '2099-12-31', 'Example-A', 4064, 'GR', 60, 120, 'IRAC', '4A'),
 ('BANNED', 'active', '2099-12-31', 'Example-B', 300, 'GR', 60, 120, 'IRAC', '4A'),
 ('REVOKED', 'revoked', '2099-12-31', 'Example-A', 300, 'GR', 60, 120, 'IRAC', '4A'),
 ('EXPIRED', 'active', '2001-01-01', 'Example-A', 300, 'GR', 60, 120, 'IRAC', '4A'),
 ('UNKNOWN', 'unknown', NULL, 'Example-A', 300, 'GR', 60, 120, 'IRAC', '4A');

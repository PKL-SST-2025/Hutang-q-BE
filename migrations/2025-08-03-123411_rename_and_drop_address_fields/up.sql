ALTER TABLE users
DROP COLUMN permanent_address;

ALTER TABLE users
RENAME COLUMN present_address TO address;

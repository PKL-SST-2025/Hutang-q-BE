ALTER TABLE users
ADD COLUMN permanent_address TEXT;

ALTER TABLE users
RENAME COLUMN address TO present_address;

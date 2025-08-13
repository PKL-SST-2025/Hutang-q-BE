-- This file should undo anything in `up.sql`
ALTER TABLE users
DROP COLUMN full_name,
DROP COLUMN date_of_birth,
DROP COLUMN present_address,
DROP COLUMN permanent_address,
DROP COLUMN city,
DROP COLUMN postal_code,
DROP COLUMN country;



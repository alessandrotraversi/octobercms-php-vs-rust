-- Runs once, when the MariaDB volume is created (ADR 0019).
-- october_rs is created from MARIADB_DATABASE; october_v4 is the PHP edition's database.
CREATE DATABASE IF NOT EXISTS october_v4 CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci;
GRANT ALL PRIVILEGES ON october_v4.* TO 'october'@'%';
FLUSH PRIVILEGES;

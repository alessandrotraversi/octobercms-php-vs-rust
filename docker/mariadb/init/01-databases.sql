-- Runs once, when the MariaDB volume is created (ADR 0022).
-- october_rs: October RS (created by MARIADB_DATABASE). october_v4: the PHP edition's database.
-- october_rs_test: an empty database for the MariaDB tests (TEST_MARIADB_URL).
CREATE DATABASE IF NOT EXISTS october_v4 CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci;
CREATE DATABASE IF NOT EXISTS october_rs_test CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci;
GRANT ALL PRIVILEGES ON october_v4.* TO 'october'@'%';
GRANT ALL PRIVILEGES ON october_rs_test.* TO 'october'@'%';
FLUSH PRIVILEGES;

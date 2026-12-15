-- Global default PUBLIC execute cannot be removed by a per-schema REVOKE alone.
ALTER DEFAULT PRIVILEGES REVOKE EXECUTE ON FUNCTIONS FROM PUBLIC;

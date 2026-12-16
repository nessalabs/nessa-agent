ALTER TABLE project_sources ADD COLUMN provider_registration TEXT
    CHECK (provider_registration IS NULL OR
        (kind = 'nessa' AND state = 'armed' AND repo_id IS NULL AND repo_name IS NULL
         AND length(provider_registration) = 36));

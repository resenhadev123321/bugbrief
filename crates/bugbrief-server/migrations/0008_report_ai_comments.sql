-- AI answers are directly posted to the existing report chat; no separate chat history.
ALTER TABLE report_comments ADD COLUMN ai_model TEXT;
ALTER TABLE report_comments ADD COLUMN ai_question TEXT;
ALTER TABLE report_comments ADD CONSTRAINT report_comments_ai_metadata_check CHECK (
    (ai_model IS NULL AND ai_question IS NULL) OR
    (ai_model IS NOT NULL AND char_length(ai_model) BETWEEN 1 AND 160
     AND (ai_question IS NULL OR char_length(ai_question) <= 4000))
);

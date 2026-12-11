-- Benefits of the job ("Vale-refeição", "Plano de saúde"...): a JSON array of short texts, filled
-- by the person or by an agent from the job description.
ALTER TABLE applications ADD COLUMN benefits TEXT NOT NULL DEFAULT '[]';

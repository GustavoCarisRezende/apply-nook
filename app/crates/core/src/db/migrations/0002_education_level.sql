-- Type of education ("Ensino técnico", "Ensino superior"...); `level_other` is the person's
-- own text when the type is 'other'.
ALTER TABLE education ADD COLUMN level TEXT;
ALTER TABLE education ADD COLUMN level_other TEXT;

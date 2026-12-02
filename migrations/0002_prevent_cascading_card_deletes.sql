-- Liquibase used CASCADE for the card owner foreign key.
-- Swap that constraint atomically and leave existing NO ACTION keys in place.
DO $$
DECLARE
    owner_constraint name;
BEGIN
    FOR owner_constraint IN
        SELECT conname
        FROM pg_constraint
        WHERE contype = 'f'
          AND conrelid = 'cards'::regclass
          AND confrelid = 'users'::regclass
          AND confdeltype = 'c'
          AND conkey = ARRAY[
              (SELECT attnum FROM pg_attribute
               WHERE attrelid = 'cards'::regclass AND attname = 'owner_id')
          ]
          AND confkey = ARRAY[
              (SELECT attnum FROM pg_attribute
               WHERE attrelid = 'users'::regclass AND attname = 'id')
          ]
    LOOP
        EXECUTE format(
            'ALTER TABLE cards DROP CONSTRAINT %I,
             ADD CONSTRAINT %I FOREIGN KEY (owner_id) REFERENCES users(id) ON DELETE NO ACTION',
            owner_constraint, owner_constraint
        );
    END LOOP;
END $$;

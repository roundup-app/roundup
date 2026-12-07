-- RC8901f: `import.list` asks per listed session whether a node holds it; an index answers each in one lookup.
CREATE INDEX IF NOT EXISTS nodes_conversation ON nodes(conversation_id) WHERE conversation_id IS NOT NULL;

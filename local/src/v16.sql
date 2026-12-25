-- One set of local signals per original answer. No prompt, answer, account or model copy.
CREATE TABLE turn_metrics (
    turn INTEGER PRIMARY KEY REFERENCES turns(id) ON DELETE CASCADE,
    task TEXT,
    retry INTEGER NOT NULL DEFAULT 0 CHECK(retry IN (0,1)),
    stopped INTEGER NOT NULL DEFAULT 0 CHECK(stopped IN (0,1)),
    elapsed_ms INTEGER CHECK(elapsed_ms >= 0),
    preference TEXT CHECK(preference IN ('useful','missed')),
    revision INTEGER NOT NULL DEFAULT 0 CHECK(revision >= 0)
) STRICT;

-- A copied answer has no independent dispatch. Include older original live rows
-- with a settled result, but never infer a start from a legacy interruption.
CREATE VIEW score_inputs AS
SELECT h.project, h.id AS chat, t.id AS turn, t.created, t.state,
       coalesce(l.origin,'ollama') AS origin,
       coalesce(l.model, CASE t.lane WHEN 0 THEN h.model ELSE h.second_model END) AS model,
       coalesce(l.digest, CASE t.lane WHEN 0 THEN h.digest ELSE h.second_digest END) AS digest,
       (coalesce(m.retry,0) OR coalesce(l.attempt>1,0)) AS retry, coalesce(m.stopped,0) AS stopped,
       coalesce(m.revision,0) AS revision,m.preference,m.task,m.elapsed_ms,t.duration_ns,
       coalesce(l.series,t.id) AS family,
       CASE WHEN l.dispatch='queued' OR o.phase='unsent' THEN 0
            WHEN l.dispatch='started' OR o.phase IN ('complete','length','uncertain')
                OR t.state IN ('complete','length') THEN 1
            ELSE NULL END AS started
  FROM threads h JOIN turns t ON t.thread=h.id
  LEFT JOIN live_routes l ON l.turn=t.id AND l.thread=h.id
  LEFT JOIN local_outbox o ON o.turn=t.id
  LEFT JOIN turn_metrics m ON m.turn=t.id
 WHERE (o.turn IS NOT NULL OR (l.turn IS NOT NULL AND l.source_turn IS NULL))
   AND t.state!='streaming';
PRAGMA user_version=16;

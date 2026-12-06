# Independent follow-up (7ee51c2, degree 512 only)

Checkpoint: the `graph.py` reference uses the **stored** inverse of the global
sigma as an exact number; it is not the analytic Falcon parameter. Also,
§3.5's large upper bound does not establish an attainable center outside the
guard. Revisit this with the *metric-weighted* norm: in exact arithmetic LDL
preserves the sum of squared residuals weighted by leaf metrics. On the right
the metric is q²/D, so ||(B/D)u|| is controlled by max |B|/(q sqrt(D)),
not by max |B/D| times an independently maximized Euclidean norm.

No profile change authorized. Do not equate any test with qualification.

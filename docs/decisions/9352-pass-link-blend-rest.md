## #9352 - A pass link starts over the corner rest of Blend turns

**Decided.** Where blend rest stands over the floor of the level above at the
start of a restart inside a level, `pass_link` plans the restart again from over
that rest (`blend_rest::restart_over`, the rule of the level change of #9219).
A straight feed through the rest of more than one stepdown is named
(`BLEND_REST_FEED`), thus a tilted plane refuses it.

**Dropped.** A refusal by name: the job of the issue is valid and an entry from
higher up cuts it.

**Cost to change later.** Small: one function and its one call.

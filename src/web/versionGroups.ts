import type { Commit } from '../storage/github';

/**
 * The shared mode saves often while someone works on the plan. In the list of
 * versions, saves close together count as one editing session; its newest
 * save stands for it, the others can be shown on demand.
 */

/** Saves at most this far apart belong to the same session. */
export const SESSION_GAP_MS = 10 * 60_000;

export interface VersionGroup {
  /** The session's newest save. */
  latest: Commit;
  /** All saves of the session, newest first. */
  commits: Commit[];
}

/** Groups commits given newest first. Commits without a date stay on their own. */
export const groupCommits = (commits: Commit[], gapMs = SESSION_GAP_MS): VersionGroup[] => {
  const groups: VersionGroup[] = [];
  let previous: number | null = null;
  for (const commit of commits) {
    const time = Date.parse(commit.date);
    const group = groups.at(-1);
    if (group && previous !== null && !Number.isNaN(time) && previous - time <= gapMs) {
      group.commits.push(commit);
    } else {
      groups.push({ latest: commit, commits: [commit] });
    }
    previous = Number.isNaN(time) ? null : time;
  }
  return groups;
};

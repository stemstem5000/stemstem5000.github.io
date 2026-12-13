import { describe, expect, it } from 'vitest';
import { groupCommits } from '../../src/web/versionGroups';

const at = (sha: string, time: string) => ({ sha, date: `2026-12-13T${time}:00Z` });

describe('version groups', () => {
  it('put saves close together into one session', () => {
    const groups = groupCommits([at('f', '19:15'), at('e', '19:14'), at('d', '18:54'), at('c', '18:53'), at('b', '18:47'), at('a', '18:20')]);
    expect(groups.map((g) => [g.latest.sha, g.commits.length])).toEqual([['f', 2], ['d', 3], ['a', 1]]);
  });

  it('keep commits without a date apart', () => {
    expect(groupCommits([{ sha: 'b', date: '' }, { sha: 'a', date: '' }])).toHaveLength(2);
  });
});

import { describe, expect, it } from 'vitest';
import { parseRequest, requestLink } from '../../src/web/householdRequest';

describe('household requests', () => {
  it('travel as a link and are read back', () => {
    const link = requestLink({ name: ' WG Bern ', message: 'Hallo, hier ist Anna 👋' }, 'https://example.org/app/');
    expect(link.startsWith('https://example.org/app/#request=')).toBe(true);
    expect(parseRequest(link)).toEqual({ name: 'WG Bern', message: 'Hallo, hier ist Anna 👋' });
  });

  it('reject anything else', () => {
    expect(parseRequest('https://example.org/app/#join=abc')).toBeUndefined();
    expect(parseRequest('#request=kaputt')).toBeUndefined();
    expect(parseRequest(requestLink({ name: '   ', message: '' }, ''))).toBeUndefined();
    expect(parseRequest(requestLink({ name: 'x'.repeat(101), message: '' }, ''))).toBeUndefined();
  });
});

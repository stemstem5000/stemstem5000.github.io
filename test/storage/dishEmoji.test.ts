import { describe, expect, it } from 'vitest';
import { createExamplePlan } from '../../src/domain';
import { dishEmoji } from '../../src/web/dishEmoji';

describe('dish symbols', () => {
  it('fit the dish', () => {
    expect(dishEmoji('Spaghetti Bolognese')).toBe('🍝');
    expect(dishEmoji('Älplermagronen')).toBe('🍝');
    expect(dishEmoji('Gemüsecurry mit Reis')).toBe('🍛');
    expect(dishEmoji('Lachs mit Ofengemüse')).toBe('🐟');
    expect(dishEmoji('Ramen')).toBe('🍜');
    expect(dishEmoji('Omelette mit Salat')).toBe('🍳');
    expect(dishEmoji('Fondue chinoise')).toBe('🍲');
    expect(dishEmoji('Raclette')).toBe('🧀');
    expect(dishEmoji('Zürcher Geschnetzeltes mit Rösti')).toBe('🥩');
    expect(dishEmoji('Spiegeleier auf Toast')).toBe('🍳');
    expect(dishEmoji('Bibimbap')).toBe('🍚');
    expect(dishEmoji('Hand Pulled Noodles')).toBe('🍜');
    expect(dishEmoji('Omas Spezial', ['Protein', 'Ei'])).toBe('🍳');
  });

  it('fall back to the tags, then to nothing', () => {
    expect(dishEmoji('Omas Spezial', ['vegetarisch'])).toBe('🥦');
    expect(dishEmoji('Omas Spezial')).toBeUndefined();
    // «Breitfeld» contains «ei» but not the word «Ei».
    expect(dishEmoji('Breitfeld')).toBeUndefined();
  });

  it('cover most examples', () => {
    const meals = createExamplePlan().meals;
    const without = meals.filter((m) => !dishEmoji(m.name, m.tags)).map((m) => m.name);
    expect(without.length).toBeLessThanOrEqual(2);
  });
});

import assert from 'node:assert/strict';
import test from 'node:test';
import type { OpenSpecScan } from './openspec.js';
import { reviewBehaviors } from './design-review.js';

const scan = (text: string, requirementId = 'feature/design'): OpenSpecScan => ({
  requirements: [{ requirementId, source: { file: 'spec.md', line: 1, text: '' }, text }],
  references: [],
  requirementIds: [requirementId],
  removedIds: [],
  waivers: [],
  verifies: [],
});

test('feature-design/Behavior review identifies additions and parses scenarios', () => {
  const [review] = reviewBehaviors(
    scan('', 'other/id'),
    scan(
      'The service MUST respond.\n\n#### Scenario: accepted\n  Given a valid request\n  When submitted\n  Then return success',
    ),
  );
  assert.equal(review?.kind, 'added');
  assert.deepEqual(review?.examples, [
    { name: 'accepted', given: 'a valid request', when: 'submitted', then: 'return success' },
  ]);
  assert.deepEqual(review?.concerns, []);
});

test('feature-design/Behavior review normalizes formatting and flags ambiguity and conflicts', () => {
  const before = scan(
    'The service MUST respond.\n\n#### Scenario: accepted\nGiven a request\nWhen submitted\nThen success',
  );
  const after = scan(
    'The service MUST respond.\n\n#### Scenario: accepted\n  Given a request\n  When submitted\n  Then failure\n\n#### Scenario: accepted\nGiven a request\nWhen submitted\nThen success\n\nTBD',
  );
  const [review] = reviewBehaviors(before, after);
  assert.equal(review?.kind, 'modified');
  assert.ok(review?.concerns.includes('Duplicate scenario names.'));
  assert.ok(review?.concerns.includes('Conflicting outcomes for the same GIVEN and WHEN.'));
  assert.ok(review?.concerns.includes('Ambiguous placeholder text.'));
});

test('feature-design/Behavior review reports missing structural parts and ignores prior-only IDs', () => {
  const before = scan('old', 'feature/old');
  const after = scan(
    'Unclear statement.\n\n#### Scenario: incomplete\nGiven context',
    'feature/new',
  );
  const reviews = reviewBehaviors(before, after);
  assert.equal(reviews.length, 1);
  assert.equal(reviews[0]?.kind, 'added');
  assert.ok(reviews[0]?.concerns.includes('Missing normative rule (SHALL or MUST).'));
  assert.ok(reviews[0]?.concerns.includes('Scenario missing WHEN.'));
  assert.ok(reviews[0]?.concerns.includes('Scenario missing THEN.'));
});

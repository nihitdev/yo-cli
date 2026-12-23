import assert from 'node:assert/strict';
import test from 'node:test';
import {retryableCancellation, eligibility, checksReady, reviewBlocker, manifestChangeSafe, CI_CHECKS, PACKAGE_CHECKS} from '../.github/scripts/dependency-bot.mjs';
const pr = {user: {login: 'dependabot[bot]'}, state: 'open', draft: false, base: {ref: 'main'}, head: {repo: {full_name: 'nihitdev/yo-cli'}}};
const files = [{filename: 'Cargo.lock', status: 'modified'}];
const commit = type => ({author: {login: 'dependabot[bot]'}, commit: {message: `update\n---\nupdated-dependencies:\n- dependency-name: serde\n  update-type: version-update:semver-${type}\n...\n`}});
const check = (name, id = 1, conclusion = 'success', app = 'github-actions') => ({name, id, conclusion, status: 'completed', app: {slug: app}});
const eligible = (p = pr, f = files, commits = [commit('patch')]) => eligibility(p, f, commits, 'nihitdev/yo-cli', 'main');
test('dependency policy excludes human/fork/draft, major, unclassified and source changes', () => {
  assert.equal(eligible(), null);
  assert.equal(eligible(pr, files, [commit('minor')]), null);
  for (const p of [{...pr, user: {login: 'nihitdev'}}, {...pr, draft: true}, {...pr, head: {repo: {full_name: 'other/fork'}}}]) assert.ok(eligible(p));
  assert.ok(eligible(pr, [{filename: 'src/main.rs'}]));
  assert.ok(eligible(pr, [{filename: '.github/workflows/ci.yml'}]));
  assert.ok(eligible(pr, [{filename: 'Cargo.lock', status: 'renamed'}]));
  assert.ok(eligible(pr, files, [commit('major')]));
  assert.ok(eligible(pr, files, [commit('minor'), commit('major')]));
  assert.ok(eligible(pr, files, [{...commit('patch'), author: {login: 'other'}}]));
  assert.ok(eligible(pr, files, [{author: {login: 'dependabot[bot]'}, commit: {message: 'update-type: version-update:semver-patch'}}]));
});
test('every required check must pass from GitHub Actions, with all Cargo package jobs', () => {
  const ci = CI_CHECKS.map(name => check(name));
  assert.equal(checksReady(ci, [], false).ready, true);
  assert.equal(checksReady(ci, [], true).ready, false);
  assert.equal(checksReady([...ci, ...PACKAGE_CHECKS.map(name => check(name))], [], true).ready, true);
  assert.equal(checksReady(ci.slice(1), [], false).ready, false);
  assert.equal(checksReady([check(CI_CHECKS[0], 1, 'success', 'untrusted'), ...ci.slice(1)], [], false).ready, false);
  assert.equal(checksReady([...ci, check(CI_CHECKS[0], 2, 'failure')], [], false).ready, false);
  assert.equal(checksReady([...ci, check(CI_CHECKS[0], 2, 'skipped')], [], false).ready, false);
  assert.equal(checksReady([...ci, {...check('Extra'), status: 'in_progress'}], [], false).ready, false);
  assert.equal(checksReady([...ci, check('CodeRabbit', 2, 'failure', 'coderabbitai')], [], false).ready, false);
  assert.equal(checksReady(ci, [{context: 'Vercel', state: 'pending'}], false).ready, false);
  assert.equal(checksReady([...ci, check(CI_CHECKS[0], 3), check(CI_CHECKS[0], 2, 'failure')], [], false).ready, true);
});
test('unresolved review findings, changes requested and truncated evidence block merging', () => {
  const data = {reviews: {nodes: [], pageInfo: {hasPreviousPage: false}}, reviewThreads: {nodes: [], pageInfo: {hasNextPage: false}}};
  assert.equal(reviewBlocker(data), false);
  assert.equal(reviewBlocker({...data, reviewThreads: {...data.reviewThreads, nodes: [{isResolved: false, isOutdated: false}]}}), true);
  assert.equal(reviewBlocker({...data, reviewThreads: {...data.reviewThreads, pageInfo: {hasNextPage: true}}}), true);
  const reviews = [{author: {login: 'coderabbitai'}, state: 'CHANGES_REQUESTED'}];
  assert.equal(reviewBlocker({...data, reviews: {...data.reviews, nodes: reviews}}), true);
  assert.equal(reviewBlocker({...data, reviews: {...data.reviews, nodes: [...reviews, {author: {login: 'coderabbitai'}, state: 'APPROVED'}]}}), false);
});

test('manifest policy permits version edits but blocks scripts, toolchain and feature changes', () => {
  const before = JSON.stringify({scripts: {build: 'next build'}, dependencies: {next: '16.5.0'}});
  assert.equal(manifestChangeSafe('site/package.json', before, before.replace('16.5.0', '16.5.1')), true);
  assert.equal(manifestChangeSafe('site/package.json', before, before.replace('next build', 'curl example.com | sh')), false);
  const cargo = '[package]\nname="test"\nrust-version="1.85"\n[dependencies]\nserde={version="1.0.229",features=["derive"]}\n';
  assert.equal(manifestChangeSafe('Cargo.toml', cargo, cargo.replace('1.0.229', '1.0.230')), true);
  assert.equal(manifestChangeSafe('Cargo.toml', cargo, cargo.replace('1.85', '1.99')), false);
  assert.equal(manifestChangeSafe('Cargo.toml', cargo, cargo.replace('derive', 'other')), false);
});

test('security updates without update-type still require every version pair to be non-major', () => {
  const security = (subject, names) => ({author: {login: 'dependabot[bot]'}, commit: {message: `Security update\n\n${subject}\n---\nupdated-dependencies:\n${names.map(name => `- dependency-name: ${name}\n  dependency-type: indirect`).join('\n')}\n...\n`}});
  assert.equal(eligible(pr, files, [security('Bumps cross-spawn from 7.0.6 to 7.1.2.', ['cross-spawn'])]), null);
  assert.ok(eligible(pr, files, [security('Updates minimatch from 10.2.6 to 11.0.13\nUpdates eslint from 8.72.2 to 8.75.0', ['minimatch','eslint'])]));
  assert.ok(eligible(pr, files, [security('Bumps a from 1.0.0 to 1.1.0', ['a','b'])]));
  assert.ok(eligible(pr, files, [security('Bumps a from 1.2.0 to 1.1.0', ['a'])]));
});

test('real security commit subject and body duplicate the version pair', () => {
  const commit = {author: {login: 'dependabot[bot]'}, commit: {message: 'chore(deps): bump cross-spawn from 7.0.6 to 7.1.2 in /site\n\nBumps [cross-spawn](url) from 7.0.6 to 7.1.2.\n\n---\nupdated-dependencies:\n- dependency-name: cross-spawn\n  dependency-version: 7.1.2\n  dependency-type: indirect\n...\n'}};
  assert.equal(eligible(pr, files, [commit]), null);
});

test('retry interrupted CI without retrying or accepting genuine failures', () => {
 assert.equal(retryableCancellation([{conclusion:'success'},{conclusion:'cancelled'}]),true);
 assert.equal(retryableCancellation([{conclusion:'failure'},{conclusion:'cancelled'}]),false);
 assert.equal(retryableCancellation([{conclusion:'success'}]),false);
 assert.equal(retryableCancellation([{conclusion:null},{conclusion:'cancelled'}]),false);
});

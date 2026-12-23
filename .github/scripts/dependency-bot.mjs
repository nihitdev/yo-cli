import {isDeepStrictEqual} from 'node:util';
import {execFileSync} from 'node:child_process';
// Run only from the default branch with a repository-scoped Actions token.
export const CI_CHECKS = ['Repository checks', 'Check on ubuntu-latest', 'Check on windows-latest',
  'Check on macos-latest', 'Rust 1.85 compatibility', 'Website checks', 'Dependency review'];
export const PACKAGE_CHECKS = ['native', 'metadata', 'aur', 'nix (ubuntu-latest)', 'nix (macos-latest)',
  'opensuse', 'alpine', 'void', 'snap', 'flatpak'];
const allowedFiles = new Set(['Cargo.toml', 'Cargo.lock', 'site/package.json', 'site/package-lock.json',
  'packages/npm/package.json', 'packages/npm/package-lock.json']);

export function eligibility(pr, files, commits, repository, branch) {
  if (pr.user.login !== 'dependabot[bot]' || pr.draft || pr.state !== 'open' ||
      pr.base.ref !== branch || pr.head.repo?.full_name !== repository) return 'Not a same-repository Dependabot PR to the default branch';
  if (!files.length || files.some(f => !allowedFiles.has(f.filename) || f.status === 'renamed' || f.status === 'removed')) return 'Changes extend beyond dependency manifests and lockfiles';
  const messages = commits.filter(c => c.author?.login === 'dependabot[bot]').map(c => c.commit.message);
  const types = messages.flatMap(message => {
    const metadata = message.match(/\nupdated-dependencies:\n([\s\S]*?)\n\.\.\.(?:\n|$)/)?.[1] ?? '';
    const count = [...metadata.matchAll(/^- dependency-name: /gm)].length;
    if (!count) return ['unknown'];
    const declared = [...metadata.matchAll(/^\s+update-type: (\S+)\s*$/gm)].map(m => m[1]);
    if (declared.length === count) return declared;
    // Security-update commits omit update-type. Verify every explicit version pair instead.
    const pairs = [...message.split('\n').slice(1).join('\n').matchAll(/\bfrom (\d+)\.(\d+)\.(\d+) to (\d+)\.(\d+)\.(\d+)(?=[.\s]|$)/g)];
    if (pairs.length !== count) return ['unknown'];
    return pairs.map(pair => {
      const [major, minor, patch, nextMajor, nextMinor, nextPatch] = pair.slice(1).map(Number);
      if (major !== nextMajor || nextMinor < minor || (nextMinor === minor && nextPatch < patch)) return 'major-or-downgrade';
      return nextMinor > minor ? 'version-update:semver-minor' : 'version-update:semver-patch';
    });
  });
  if (!types.length || types.some(t => !['version-update:semver-patch', 'version-update:semver-minor'].includes(t))) return 'Major, unclassified, or non-version updates need maintainer review';
  return null;
}

export function manifestChangeSafe(path, before, after) {
  const normalize = value => {
    const doc = structuredClone(value);
    for (const key of ['dependencies', 'devDependencies', 'optionalDependencies', 'peerDependencies']) {
      if (doc[key]) for (const name of Object.keys(doc[key])) doc[key][name] = '<version>';
    }
    return doc;
  };
  if (path.endsWith('.json')) return isDeepStrictEqual(normalize(JSON.parse(before)), normalize(JSON.parse(after)));
  // Python's standard TOML parser handles quoted keys and workspace/target tables.
  // Only data is passed over stdin; no PR code or dependency is executed.
  const python = `import json,sys,tomllib
pair=json.load(sys.stdin)
def normalize(text):
 d=tomllib.loads(text)
 def dependencies(table):
  for key in ('dependencies','dev-dependencies','build-dependencies'):
   if key not in table: continue
   for name,entry in table[key].items():
    if isinstance(entry,str): table[key][name]='<version>'
    elif isinstance(entry,dict) and 'version' in entry: entry['version']='<version>'
 dependencies(d)
 dependencies(d.get('workspace',{}))
 for target in d.get('target',{}).values(): dependencies(target)
 return d
print(json.dumps([normalize(text) for text in pair]))`;
  const [oldDoc, newDoc] = JSON.parse(execFileSync('python3', ['-c', python], {input: JSON.stringify([before, after]), encoding: 'utf8', timeout: 5000, maxBuffer: 4 * 1024 * 1024}));
  return isDeepStrictEqual(oldDoc, newDoc);
}

export function checksReady(checks, statuses, cargo) {
  // Ignore superseded attempts, but never treat a missing or skipped required check as a pass.
  const latest = new Map();
  for (const check of checks) {
    const key = `${check.app?.slug}:${check.name}`;
    if (!latest.has(key) || check.id > latest.get(key).id) latest.set(key, check);
  }
  const required = [...CI_CHECKS, ...(cargo ? PACKAGE_CHECKS : [])];
  const missing = required.filter(name => ![...latest.values()].some(c => c.name === name && c.app?.slug === 'github-actions'));
  const failing = [...latest.values()].filter(c => c.status !== 'completed' || !['success', 'neutral', 'skipped'].includes(c.conclusion));
  const requiredFailed = [...latest.values()].filter(c => c.app?.slug === 'github-actions' && required.includes(c.name) && c.conclusion !== 'success');
  const latestStatuses = new Map();
  for (const status of statuses) if (!latestStatuses.has(status.context)) latestStatuses.set(status.context, status);
  const statusFailures = [...latestStatuses.values()].filter(s => s.state !== 'success');
  return {ready: !missing.length && !failing.length && !requiredFailed.length && !statusFailures.length, missing};
}

export function retryableCancellation(jobs) {
  return jobs.some(job => job.conclusion === 'cancelled') &&
    jobs.every(job => ['success', 'skipped', 'neutral', 'cancelled'].includes(job.conclusion));
}

export function reviewBlocker(data) {
  if (data.reviewThreads.pageInfo.hasNextPage || data.reviews.pageInfo.hasPreviousPage) return true;
  if (data.reviewThreads.nodes.some(t => !t.isResolved && !t.isOutdated)) return true;
  const reviews = new Map();
  for (const review of data.reviews.nodes) {
    if (review.author && ['APPROVED', 'CHANGES_REQUESTED', 'DISMISSED'].includes(review.state)) reviews.set(review.author.login, review.state);
  }
  return [...reviews.values()].includes('CHANGES_REQUESTED');
}

export async function run({github, context, core}) {
  const repo = context.repo;
  const repository = `${repo.owner}/${repo.repo}`;
  const {data: info} = await github.rest.repos.get(repo);
  const branch = info.default_branch;
  const pulls = await github.paginate(github.rest.pulls.list, {...repo, state: 'open', base: branch, per_page: 100});
  const summary = [];
  for (const candidate of pulls.filter(pr => pr.user.login === 'dependabot[bot]').sort((a, b) => a.number - b.number)) {
    const pull_number = candidate.number;
    const {data: pr} = await github.rest.pulls.get({...repo, pull_number});
    const files = await github.paginate(github.rest.pulls.listFiles, {...repo, pull_number, per_page: 100});
    const commits = await github.paginate(github.rest.pulls.listCommits, {...repo, pull_number, per_page: 100});
    const held = eligibility(pr, files, commits, repository, branch);
    if (held) { summary.push(`#${pull_number}: held — ${held}`); continue; }
    let manifestSafe = true;
    for (const file of files.filter(f => f.filename === 'Cargo.toml' || f.filename.endsWith('/package.json'))) {
      const contents = [];
      for (const ref of [pr.base.sha, pr.head.sha]) {
        const {data} = await github.rest.repos.getContent({...repo, path: file.filename, ref});
        if (!data.content || data.encoding !== 'base64') throw new Error('Manifest content unavailable');
        contents.push(Buffer.from(data.content, 'base64').toString('utf8'));
      }
      if (!manifestChangeSafe(file.filename, ...contents)) manifestSafe = false;
    }
    if (!manifestSafe) { summary.push(`#${pull_number}: non-version manifest changes need review`); continue; }
    const cargo = files.some(f => f.filename.startsWith('Cargo.'));
    const {data: base} = await github.rest.repos.getBranch({...repo, branch});
    const {data: comparison} = await github.rest.repos.compareCommitsWithBasehead({...repo, basehead: `${base.commit.sha}...${pr.head.sha}`});
    let head = pr.head.sha;
    let updated = false;
    if (comparison.behind_by > 0) {
      if (pr.mergeable === false) { summary.push(`#${pull_number}: merge conflict needs attention`); continue; }
      await github.rest.pulls.updateBranch({...repo, pull_number, expected_head_sha: head});
      head = (await github.rest.pulls.get({...repo, pull_number})).data.head.sha;
      if (head === pr.head.sha) { summary.push(`#${pull_number}: branch update pending`); continue; }
      updated = true;
    }
    const comments = await github.paginate(github.rest.issues.listComments, {...repo, issue_number: pull_number, per_page: 100});
    const reviewMarker = `<!-- yoo-dependency-review:${head} -->`;
    if (!comments.some(c => c.user.login === 'github-actions[bot]' && c.body?.includes(reviewMarker))) {
      await github.rest.issues.createComment({...repo, issue_number: pull_number,
        body: `${reviewMarker}\n@coderabbitai review\n\nAutomated dependency review requested. Merge waits for vulnerability scanning, platform tests, applicable packaging checks, and unresolved review findings.`});
      // Give the external reviewer time to start before considering a merge.
      summary.push(`#${pull_number}: requested review`);
      // CI dispatch below still runs on this invocation.
    }
    const checks = await github.paginate(github.rest.checks.listForRef, {...repo, ref: head, per_page: 100});
    const statuses = await github.paginate(github.rest.repos.listCommitStatusesForRef, {...repo, ref: head, per_page: 100});
    const gate = checksReady(checks, statuses, cargo);
    const ciMarker = `<!-- yoo-dependency-ci:${head} -->`;
    if ((updated || gate.missing.length) && !comments.some(c => c.user.login === 'github-actions[bot]' && c.body?.includes(ciMarker))) {
      for (const workflow_id of ['ci.yml', 'dependency-review.yml', ...(cargo ? ['packaging.yml'] : [])]) {
        await github.rest.actions.createWorkflowDispatch({...repo, workflow_id, ref: pr.head.ref,
          inputs: workflow_id === 'dependency-review.yml' ? {pull_number: String(pull_number)} : workflow_id === 'packaging.yml' ? {target: 'all'} : {}});
      }
      await github.rest.issues.createComment({...repo, issue_number: pull_number,
        body: `${ciMarker}\nStarted CI and dependency security scanning${cargo ? ', including all package builds' : ''} on the current branch. These checks also run after automated branch updates.`});
      summary.push(`#${pull_number}: started checks`);
      continue;
    }
    if (!gate.ready) {
      const {data: runs} = await github.rest.actions.listWorkflowRuns({...repo, workflow_id: 'ci.yml', head_sha: head, per_page: 10});
      const run = runs.workflow_runs[0];
      if (run?.status === 'completed' && ['failure', 'cancelled'].includes(run.conclusion) && run.run_attempt < 3) {
        const jobs = await github.paginate(github.rest.actions.listJobsForWorkflowRun, {...repo, run_id: run.id, per_page: 100});
        if (retryableCancellation(jobs)) {
          await github.request('POST /repos/{owner}/{repo}/actions/runs/{run_id}/rerun-failed-jobs', {...repo, run_id: run.id});
          summary.push(`#${pull_number}: retrying interrupted CI jobs (attempt ${run.run_attempt + 1})`);
          continue;
        }
      }
    }
    if (!gate.ready || !comments.some(c => c.user.login === 'github-actions[bot]' && c.body?.includes(reviewMarker))) {
      summary.push(`#${pull_number}: waiting for checks/review`); continue;
    }
    const reviewData = await github.graphql(`query($owner:String!,$repo:String!,$number:Int!) {
      repository(owner:$owner,name:$repo) { pullRequest(number:$number) {
        reviews(last:100) { nodes { author {login} state } pageInfo {hasPreviousPage} }
        reviewThreads(first:100) { nodes {isResolved isOutdated} pageInfo {hasNextPage} }
      }} }`, {owner: repo.owner, repo: repo.repo, number: pull_number});
    if (reviewBlocker(reviewData.repository.pullRequest)) { summary.push(`#${pull_number}: unresolved review findings`); continue; }
    const {data: fresh} = await github.rest.pulls.get({...repo, pull_number});
    if (fresh.head.sha !== head || fresh.state !== 'open' || fresh.mergeable !== true) { summary.push(`#${pull_number}: PR changed; checking again later`); continue; }
    const reviews = await github.paginate(github.rest.pulls.listReviews, {...repo, pull_number, per_page: 100});
    if (!reviews.some(r => r.user.login === 'github-actions[bot]' && r.commit_id === head && r.state === 'APPROVED')) {
      await github.rest.pulls.createReview({...repo, pull_number, commit_id: head, event: 'APPROVE',
        body: 'Dependency policy review passed: same-repository Dependabot patch/minor update, dependency-only paths, high/critical vulnerability scan, all required CI and applicable package checks, and no unresolved review findings. CodeRabbit is advisory; a skipped CodeRabbit check is not treated as an AI approval.'});
    }
    const {data: currentBase} = await github.rest.repos.getBranch({...repo, branch});
    if (currentBase.commit.sha !== base.commit.sha) { summary.push(`#${pull_number}: base advanced; checking again later`); continue; }
    // The head SHA guards against a push racing the merge. Only one bot merge runs at a time.
    const {data: result} = await github.rest.pulls.merge({...repo, pull_number, sha: head, merge_method: 'squash'});
    if (!result.merged) throw new Error(`GitHub refused #${pull_number}: ${result.message}`);
    summary.push(`#${pull_number}: reviewed and merged`);
    // GITHUB_TOKEN merges do not trigger push workflows; dispatch these explicitly.
    await github.rest.actions.createWorkflowDispatch({...repo, workflow_id: 'ci.yml', ref: branch});
    if (cargo) await github.rest.actions.createWorkflowDispatch({...repo, workflow_id: 'refresh-vendor.yml', ref: branch});
    break; // Let the next run test remaining PRs against this new base.
  }
  for (const line of summary) core.info(line);
  await core.summary.addHeading('Dependency bot').addList(summary.length ? summary : ['No dependency PRs to process.']).write();
}

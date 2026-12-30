/** A maintenance release and, if published, the associated Windows build. */
export type Version = { branch: string; patch: number; hotfix: number | null; base: string };
const builds: Record<string, Record<number, number>> = {
  '6.3.3': {
    650: 1,
    676: 2,
    711: 3,
    828: 4,
    842: 6,
    876: 7,
    915: 8,
    999: 9,
    1016: 11,
    1046: 12,
    1105: 13,
    1121: 14,
    1197: 15,
    1199: 16,
    1205: 18,
  },
  '6.2.8': {
    243: 2,
    263: 3,
    317: 4,
    416: 5,
    431: 6,
    471: 7,
    910: 9,
    948: 10,
    982: 11,
    1032: 12,
    1045: 13,
    1084: 15,
    1085: 18,
    1088: 19,
  },
};

export function parseVersion(value?: string | null): Version | null {
  const m = /^v?(\d{1,2}\.\d{1,2})\.(\d{1,3})(?:-h(\d{1,3})|[-.]c?(\d{1,6}))?$/i.exec(
    value?.trim() ?? '',
  );
  if (!m) return null;
  const [, branch, patch, h, build] = m;
  const base = branch + '.' + patch;
  return {
    branch,
    patch: +patch,
    base,
    hotfix: h ? +h : build ? (builds[base]?.[+build] ?? null) : 0,
  };
}

export type Issue = {
  id: string;
  title: string;
  category: string;
  branch: string;
  status: 'fixed' | 'known';
  release: string;
  scope: string;
  symptoms: string;
  signals: string[];
  tests: string[];
  resolution: string[];
  verify: string;
  url: string;
};
export type Relevance = 'listed' | 'before fix' | 'fix published' | 'different release' | 'unknown';

export function relevance(installed: string | null, item: Issue): Relevance {
  const v = parseVersion(installed),
    note = parseVersion(item.release);
  if (!v || !note) return 'unknown';
  if (v.branch !== note.branch) return 'different release';
  if (v.patch === note.patch && (v.hotfix === null || note.hotfix === null)) return 'unknown';
  const delta = v.patch - note.patch || (v.hotfix ?? 0) - (note.hotfix ?? 0);
  if (item.status === 'known') return delta === 0 ? 'listed' : 'different release';
  return delta < 0 ? 'before fix' : 'fix published';
}

// Require both a release lead and a symptom. An earlier build alone cannot prove a defect.
export function correlate(items: Issue[], installed: string | null, messages: string[]) {
  const haystack = messages.map((m) => m.toLowerCase());
  return items.flatMap((issue) => {
    const relation = relevance(installed, issue);
    if (relation !== 'listed' && relation !== 'before fix') return [];
    const index = haystack.findIndex((m) =>
      issue.signals.some((s) => s.length >= 5 && m.includes(s.toLowerCase())),
    );
    return index < 0 ? [] : [{ issue, relation, index }];
  });
}

// Index titles, Rust identifiers and short descriptions separately so that
// typing an exact method name leads to its signature before prose mentions.
const words = (s) =>
  s
    .replace(/([a-z0-9])([A-Z])/g, "$1 $2")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, " ")
    .trim();

export function searchIndex(entries) {
  const data = entries.map((entry) => {
    const title = words(entry.title);
    const scope = words(entry.scope);
    const name = words(entry.title.split("::").at(-1));
    const path = entry.path.startsWith("/docs/api/")
      ? words(entry.path.slice("/docs/api/".length).replace(/#\w+\./, " "))
      : "";
    return {
      entry,
      title,
      name,
      path,
      identifier: entry.title.split("::").at(-1).toLowerCase(),
      scope,
      text: words(entry.text),
      compact: title.replaceAll(" ", ""),
    };
  });
  const suggested = [
    "/docs/first-app",
    "/docs/components/context-menu",
    "/docs/guides/macos",
    "/docs/guides/headless",
    "/docs/api/lil-ui",
  ];
  return (query, limit = 40) => {
    const term = words(query);
    if (!term)
      return query.trim()
        ? []
        : suggested.flatMap((path) => entries.filter((e) => e.path === path));
    const parts = term.split(" ");
    const compact = term.replaceAll(" ", "");
    const exact = query.trim().toLowerCase();
    const hits = [];
    for (const { entry, title, name, scope, text, compact: key, path, identifier } of data) {
      let score = 0;
      if (path === term) score = 200;
      else if (identifier === exact) score = 180;
      else if (title === term) score = 160;
      else if (name === term || key === compact) score = 150;
      else if (name.startsWith(term) || title.startsWith(term)) score = 120;
      else if (title.includes(term) || key.includes(compact)) score = 100;
      else if (parts.every((p) => title.includes(p) || scope.includes(p) || text.includes(p))) {
        for (const part of parts)
          score += title.includes(part) ? 72 : scope.includes(part) ? 28 : 8;
        score /= parts.length;
      }
      if (!score) continue;
      if (!entry.path.includes("#")) score += 7;
      if (!entry.path.startsWith("/docs/api/")) score += 6;
      hits.push({ entry, score });
    }
    return hits
      .sort((a, b) => b.score - a.score)
      .slice(0, limit)
      .map((hit) => hit.entry);
  };
}

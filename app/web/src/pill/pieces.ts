/** `text` cut at each of `parts`, which come in the order they stand in it. */
export function pieces(text: string, parts: string[]): { text: string; found: boolean }[] {
  const out: { text: string; found: boolean }[] = [];
  let rest = text;
  for (const part of parts) {
    const at = rest.indexOf(part);
    if (at < 0) continue;
    if (at > 0) out.push({ text: rest.slice(0, at), found: false });
    out.push({ text: part, found: true });
    rest = rest.slice(at + part.length);
  }
  if (rest) out.push({ text: rest, found: false });
  return out;
}

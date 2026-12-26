/** Template ids are lowercase; the picker and the result strip print them as a name. */
export function styleName(id: string): string {
  if (!id) return "Style";
  return id.charAt(0).toUpperCase() + id.slice(1);
}

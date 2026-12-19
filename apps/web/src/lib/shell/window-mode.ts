export const STANDALONE_WINDOW_PARAM = "orbis_standalone";

export function isStandaloneWindow(url: {
  searchParams: { get(name: string): string | null };
}): boolean {
  return url.searchParams.get(STANDALONE_WINDOW_PARAM) === "1";
}

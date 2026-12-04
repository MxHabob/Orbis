import { locales } from "$lib/paraglide/runtime";
import { languagePackStore } from "./packs.svelte";

export type AppLocale = (typeof locales)[number];

export const localeState = $state({
  revision: 0,
});

export async function changeAppLocale(locale: AppLocale): Promise<void> {
  await languagePackStore.activatePack(locale);
  localeState.revision += 1;
}

import * as m from "$lib/paraglide/messages";
import { countries } from "@orbis/location/countries-intl";
import { orgContext } from "$lib/stores/org-context.svelte";

export const NATIONALITY_MESSAGES: Partial<
  Record<string, typeof m.nationality_sa>
> = {
  SA: m.nationality_sa,
  YE: m.nationality_ye,
  EG: m.nationality_eg,
  AE: m.nationality_ae,
  JO: m.nationality_jo,
  SY: m.nationality_sy,
  LB: m.nationality_lb,
  PS: m.nationality_ps,
  KW: m.nationality_kw,
  QA: m.nationality_qa,
  BH: m.nationality_bh,
  OM: m.nationality_om,
  IQ: m.nationality_iq,
  SD: m.nationality_sd,
  MA: m.nationality_ma,
  DZ: m.nationality_dz,
  TN: m.nationality_tn,
  LY: m.nationality_ly,
  SO: m.nationality_so,
  DJ: m.nationality_dj,
  MR: m.nationality_mr,
  IN: m.nationality_in,
  PK: m.nationality_pk,
  BD: m.nationality_bd,
  PH: m.nationality_ph,
  ID: m.nationality_id,
  MY: m.nationality_my,
  TR: m.nationality_tr,
  US: m.nationality_us,
  GB: m.nationality_gb,
  CA: m.nationality_ca,
  AU: m.nationality_au,
  FR: m.nationality_fr,
  DE: m.nationality_de,
  IT: m.nationality_it,
  ES: m.nationality_es,
  RU: m.nationality_ru,
  CN: m.nationality_cn,
  JP: m.nationality_jp,
  KR: m.nationality_kr,
  BR: m.nationality_br,
  MX: m.nationality_mx,
  NG: m.nationality_ng,
  ET: m.nationality_et,
  ZA: m.nationality_za,
};

/** Resolve localized nationality demonym for an ISO alpha-2 country code. */
export function resolveNationalityForCountry(
  countryCode?: string | null,
): string {
  const code = String(countryCode ?? "")
    .trim()
    .toUpperCase();
  if (!code) return "";
  const known = NATIONALITY_MESSAGES[code];
  if (known) return known();
  const match = countries.find((c) => c.alpha2.toUpperCase() === code);
  return match?.name ?? "";
}

/** Return the active organization's default nationality based on its country_code. */
export function getOrgDefaultNationality(): string {
  const code =
    typeof orgContext.metadata?.country_code === "string"
      ? orgContext.metadata.country_code
      : "";
  return resolveNationalityForCountry(code);
}

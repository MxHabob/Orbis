import { redirect } from "@sveltejs/kit";
import type { PageLoad } from "./$types";

export const load: PageLoad = ({ params, url }) => {
  if (url.searchParams.get("profile") === "grades") {
    redirect(307, `${url.pathname.replace(/\/$/, "")}/grades`);
  }
  return { orgId: params.orgId };
};

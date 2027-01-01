<!--
@component AcademicsLayout
Wraps all Academics routes inside a resizable double-sidebar layout
using <MainViewport>. Uses the shared SidebarNav component.
Groups: General / Assessment & Grades / Outputs
-->
<script lang="ts">
import * as m from "#lib/paraglide/messages";
import { createSectionsQuery } from "#lib/features/academics/queries";
import {
  AcademicCap,
  BookOpen,
  Calendar,
  ChartBar,
  ClipboardCheck,
  DocumentCheck,
  TaskList,
  UserBadgeCheck,
} from "@orbis/icons";
import MainViewport from "#lib/shell/main-viewport.svelte";
import SidebarNav from "#lib/shell/sidebar-nav.svelte";
import PermissionGate from "#lib/shell/permission-gate.svelte";
import ArchivedBanner from "#lib/features/academics/archived-banner.svelte";
import { MODULE_PERMISSIONS } from "#lib/core/iam/route-permissions";
import type { Snippet } from "svelte";
import type { LayoutData } from "./$types";

let { data, children }: { data: LayoutData; children: Snippet } = $props();

const sectionsQuery = createSectionsQuery(() => data.orgId);
const sectionsCount = $derived(sectionsQuery.data?.length ?? 0);

const basePath = $derived(`/${data.orgId}/academics`);

const navGroups = $derived([
  {
    items: [
      {
        path: "",
        label: m.common_nav_overview(),
        icon: AcademicCap,
      },
      {
        path: "sections",
        label: m.common_search_group_classes(),
        icon: BookOpen,
      },
      {
        path: "assignments",
        label: m.academics_nav_assignments(),
        icon: UserBadgeCheck,
      },
      {
        path: "calendar",
        label: m.academics_nav_calendar(),
        icon: Calendar,
      },
      {
        path: "schedule",
        label: m.common_exams_detail_schedule(),
        icon: Calendar,
      },
      {
        path: "attendance",
        label: m.common_promo_attendance(),
        icon: UserBadgeCheck,
      },
    ],
  },
  {
    title: m.academics_nav_group_assessment(),
    items: [
      {
        path: "grades",
        label: m.academics_nav_grade_entry(),
        icon: ClipboardCheck,
      },
      {
        path: "exams",
        label: m.common_nav_exams(),
        icon: DocumentCheck,
      },
      {
        path: "results",
        label: m.academics_nav_results_review(),
        icon: TaskList,
      },
    ],
  },
  {
    title: m.academics_nav_group_outputs(),
    items: [
      {
        path: "promotion",
        label: m.common_promo_title(),
        icon: ChartBar,
      },
      {
        path: "reports",
        label: m.common_nav_reports(),
        icon: ChartBar,
      },
      {
        path: "ministry-sync",
        label: m.academics_nav_ministry_sync(),
        icon: DocumentCheck,
      },
    ],
  },
]);
</script>

<div class="h-full w-full bg-background overflow-hidden">
  <PermissionGate anyOf={MODULE_PERMISSIONS.academics}>
    <MainViewport name="academics-workspace" leftWidth={{ default: 240, min: 200 }}>
      {#snippet left()}
        <div class="flex flex-col h-full">
          <div class="flex-1 overflow-y-auto">
            <SidebarNav
              groups={navGroups}
              {basePath}
              title={m.academics_layout_panel_title()}
            />
          </div>
        </div>
      {/snippet}

      {#snippet middle()}
        <div class="h-full w-full flex flex-col overflow-hidden">
          <ArchivedBanner />
          <div class="min-h-0 flex-1 overflow-hidden">
            {@render children()}
          </div>
        </div>
      {/snippet}
    </MainViewport>
  </PermissionGate>
</div>

<!--
@component LearningLayout
Wraps all ORBIS LEARNING routes inside a resizable double-sidebar layout
using <MainViewport>, <SidebarNav>, Entitlements gate, and <PermissionGate>.
-->
<script lang="ts">
import * as m from "$lib/paraglide/messages";
import {
  AcademicCap,
  BookOpen,
  ChartBar,
  ClipboardCheck,
  DocumentCheck,
} from "@orbis/icons";
import { Card, CardContent, CardHeader, CardTitle } from "@orbis/ui/card";
import { Button } from "@orbis/ui/button";
import MainViewport from "$lib/shell/main-viewport.svelte";
import SidebarNav from "$lib/shell/sidebar-nav.svelte";
import PermissionGate from "$lib/shell/permission-gate.svelte";
import { MODULE_PERMISSIONS } from "$lib/core/iam/route-permissions";
import { effectiveContext, entitlementsStore } from "$lib/stores";
import type { Snippet } from "svelte";
import type { LayoutData } from "./$types";

let { data, children }: { data: LayoutData; children: Snippet } = $props();

const basePath = $derived(`/${data.orgId}/learning`);
const learningEnabled = $derived(entitlementsStore.isEnabled("learning"));
const canManageCourses = $derived(
  !effectiveContext.permissionsLoaded ||
    effectiveContext.hasAnyPermission("lms:course:write", "lms:analytics:read"),
);

const navGroups = $derived([
  {
    items: [
      {
        path: "",
        label: m.learning_nav_courses(),
        icon: AcademicCap,
      },
      ...(canManageCourses
        ? [
            {
              path: "question-banks",
              label: m.learning_nav_question_banks(),
              icon: ClipboardCheck,
            },
          ]
        : []),
    ],
  },
  ...(canManageCourses
    ? [
        {
          title: m.learning_nav_group_insights(),
          items: [
            {
              path: "analytics",
              label: m.learning_nav_analytics(),
              icon: ChartBar,
            },
            {
              path: "standards",
              label: m.learning_nav_standards(),
              icon: DocumentCheck,
            },
          ],
        },
      ]
    : []),
]);
</script>

<div class="h-full w-full bg-background overflow-hidden">
  {#if !learningEnabled}
    <div class="flex h-full items-center justify-center p-6">
      <Card class="max-w-md w-full">
        <CardHeader>
          <CardTitle class="flex items-center gap-2">
            <BookOpen size={18} />
            {m.learning_title()}
          </CardTitle>
        </CardHeader>
        <CardContent class="space-y-4">
          <p class="text-sm text-muted-foreground">
            {m.learning_disabled_desc()}
          </p>
          <Button href={`/${data.orgId}/billing`} variant="outline" size="sm">
            {m.learning_manage_entitlements()}
          </Button>
        </CardContent>
      </Card>
    </div>
  {:else}
    <PermissionGate anyOf={MODULE_PERMISSIONS.learning}>
      <MainViewport name="learning-workspace" leftWidth={{ default: 240, min: 200 }}>
        {#snippet left()}
          <div class="flex flex-col h-full">
            <div class="flex-1 overflow-y-auto">
              <SidebarNav
                groups={navGroups}
                {basePath}
                title={m.learning_title()}
              />
            </div>
          </div>
        {/snippet}
        {#snippet middle()}
          <div class="h-full w-full flex flex-col overflow-hidden">
            <div class="min-h-0 flex-1 overflow-hidden">
              {@render children()}
            </div>
          </div>
        {/snippet}
      </MainViewport>
    </PermissionGate>
  {/if}
</div>

<!-- @component Clean activation row for a single compiled system module (icon-free). -->
<script lang="ts">
import * as m from "#lib/paraglide/messages";
import { Badge } from "@orbis/ui/badge";
import { Switch } from "@orbis/ui/switch";
import type { CompiledModuleDto } from "@orbis/sdk";

interface Props {
  module: CompiledModuleDto;
  description: string;
  enabled: boolean;
  licensed: boolean;
  toggling?: boolean;
  onToggle: (moduleId: string, nextEnabled: boolean) => void;
}

let {
  module,
  description,
  enabled,
  licensed,
  toggling = false,
  onToggle,
}: Props = $props();

const isDisabled = $derived(module.mandatory || !licensed || toggling);
</script>

<div class="flex flex-col justify-between gap-4 px-5 py-4 transition-colors duration-150 hover:bg-accent/35 sm:flex-row sm:items-center">
  <div class="min-w-0 space-y-1">
    <div class="flex flex-wrap items-center gap-2">
      <span class="text-sm font-semibold text-foreground">{module.display_name}</span>
      <Badge variant={module.mandatory ? "secondary" : "outline"}>
        {module.mandatory ? m.learning_badge_core() : m.learning_badge_optional()}
      </Badge>
      {#if !licensed}
        <Badge variant="outline" class="text-muted-foreground">
          {m.settings_modules_requires_license()}
        </Badge>
      {/if}
    </div>
    <p class="text-sm text-muted-foreground">{description}</p>
    <p class="font-mono text-xs text-muted-foreground/80">{module.route_prefix}</p>
  </div>

  <div class="flex shrink-0 items-center gap-3 self-end sm:self-center">
    <span class="text-xs {enabled ? 'font-medium text-primary' : 'text-muted-foreground'}">
      {enabled ? m.settings_modules_status_active() : m.settings_modules_status_inactive()}
    </span>
    <Switch
      checked={enabled}
      disabled={isDisabled}
      aria-label={module.display_name}
      onCheckedChange={(checked) => onToggle(module.id, checked)}
    />
  </div>
</div>

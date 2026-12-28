<script lang="ts">
import * as m from "#lib/paraglide/messages";
/**
 * PrintConfigPanel — Print settings panel for Multi-Up configuration.
 * Controls sheet size, orientation, gaps, cut lines, fill order, and margins.
 */
import { Input } from "@orbis/ui/input";
import { Label } from "@orbis/ui/label";
import { Switch } from "@orbis/ui/switch";
import {
  Select,
  SelectTrigger,
  SelectContent,
  SelectItem,
} from "@orbis/ui/select";
import {
  Accordion,
  AccordionContent,
  AccordionItem,
  AccordionTrigger,
} from "@orbis/ui/accordion";
import { Separator } from "@orbis/ui/separator";

import {
  isSheetSize,
  PAGE_SIZES,
  SHEET_SIZES,
  type MultiUpConfig,
  type SheetSize,
} from "@docforge/core";

let {
  config = $bindable(),
  onConfigChange,
  disabled = false,
  fullPage = false,
}: {
  config: MultiUpConfig;
  onConfigChange?: () => void;
  disabled?: boolean;
  fullPage?: boolean;
} = $props();

function sheetSizeLabel(size: SheetSize) {
  if (size === "Custom") return m.common_print_sheet_custom();
  const { width, height } = PAGE_SIZES[size];
  const name =
    size === "ID_CARD"
      ? m.common_print_sheet_id_card()
      : size === "BADGE"
        ? m.common_print_sheet_badge()
        : size;
  return `${name} (${width}×${height} mm)`;
}

function onSheetSizeChange(value: string | undefined) {
  if (!isSheetSize(value)) return;
  if (value === "Custom") {
    const current = PAGE_SIZES[config.sheetSize];
    config.customSheetWidthMm ??= current.width;
    config.customSheetHeightMm ??= current.height;
  }
  config.sheetSize = value;
  onConfigChange?.();
}

function updateCustomDimension(
  field: "customSheetWidthMm" | "customSheetHeightMm",
  input: HTMLInputElement,
) {
  const value = input.valueAsNumber;
  if (!Number.isFinite(value) || value <= 0) {
    input.value = String(
      config[field] ??
        PAGE_SIZES.Custom[field === "customSheetWidthMm" ? "width" : "height"],
    );
    return;
  }
  config[field] = value;
  onConfigChange?.();
}

function onOrientationChange(val: string) {
  if (val) {
    const orientation = val as "portrait" | "landscape";
    if (config.sheetOrientation !== orientation && config.forcedGrid) {
      const { columns, rows } = config.forcedGrid;
      config.forcedGrid = { columns: rows, rows: columns };
    }
    config.sheetOrientation = orientation;
    onConfigChange?.();
  }
}

function onFillOrderChange(val: string) {
  if (val) {
    config.fillOrder = val as "ltr-ttb" | "rtl-ttb";
    onConfigChange?.();
  }
}

const portraitGrids = [
  { columns: 1, rows: 1 },
  { columns: 1, rows: 2 },
  { columns: 2, rows: 2 },
  { columns: 2, rows: 3 },
  { columns: 2, rows: 5 },
];

const layoutPreset = $derived.by(() => {
  if (!config.forcedGrid) return "auto";
  const { columns, rows } = config.forcedGrid;
  const preset = portraitGrids.find(
    (grid) =>
      (grid.columns === columns && grid.rows === rows) ||
      (grid.columns === rows && grid.rows === columns),
  );
  return preset ? String(columns * rows) : "custom";
});

const layoutOptions = $derived([
  { value: "auto", label: m.common_print_multi_up_layout_auto() },
  { value: "1", label: m.common_print_layout_1() },
  { value: "2", label: m.common_print_multi_up_layout_2() },
  { value: "4", label: m.common_print_multi_up_layout_4() },
  { value: "6", label: m.common_print_multi_up_layout_6() },
  { value: "10", label: m.common_print_multi_up_layout_10() },
  { value: "custom", label: m.common_print_multi_up_layout_custom() },
]);

function onLayoutPresetChange(val: string) {
  if (!val) return;
  if (val === "auto") {
    config.forcedGrid = undefined;
  } else {
    const preset = portraitGrids.find(
      (grid) => grid.columns * grid.rows === Number(val),
    );
    if (preset) {
      const { columns, rows } = preset;
      config.forcedGrid =
        config.sheetOrientation === "landscape"
          ? { columns: rows, rows: columns }
          : { columns, rows };
    } else {
      config.forcedGrid ??= { columns: 2, rows: 2 };
    }
    config.scaleToFit = true;
  }
  onConfigChange?.();
}

function updateForcedGrid(field: "columns" | "rows", value: number) {
  const safe = Math.max(1, Math.min(12, Math.round(value || 1)));
  config.forcedGrid = {
    columns: field === "columns" ? safe : (config.forcedGrid?.columns ?? 1),
    rows: field === "rows" ? safe : (config.forcedGrid?.rows ?? 1),
  };
  onConfigChange?.();
}
</script>

<div class="flex w-full min-w-0 flex-col gap-4 text-start">
  <!-- Sheet Size -->
  <div class="flex flex-col gap-1.5">
    <Label class="text-xs font-semibold text-muted-foreground">
      {m.common_print_multi_up_sheet_size()}
    </Label>
    <Select type="single" value={config.sheetSize} onValueChange={onSheetSizeChange} {disabled}>
      <SelectTrigger class="h-8 w-full min-w-0 text-xs" {disabled}>
        <span class="min-w-0 flex-1 truncate text-start">{sheetSizeLabel(config.sheetSize)}</span>
      </SelectTrigger>
      <SelectContent>
        {#each SHEET_SIZES as size (size)}
          <SelectItem value={size}>{sheetSizeLabel(size)}</SelectItem>
        {/each}
      </SelectContent>
    </Select>
  </div>

  {#if config.sheetSize === "Custom"}
    <div class="grid grid-cols-2 gap-2">
      <label class="flex flex-col gap-1 text-xs">
        {m.common_print_sheet_width_mm()}
        <Input type="number" min={1} step="any" value={config.customSheetWidthMm ?? PAGE_SIZES.Custom.width}
          onchange={(event) => updateCustomDimension("customSheetWidthMm", event.currentTarget)} {disabled} />
      </label>
      <label class="flex flex-col gap-1 text-xs">
        {m.common_print_sheet_height_mm()}
        <Input type="number" min={1} step="any" value={config.customSheetHeightMm ?? PAGE_SIZES.Custom.height}
          onchange={(event) => updateCustomDimension("customSheetHeightMm", event.currentTarget)} {disabled} />
      </label>
    </div>
  {/if}

  <!-- Orientation -->
  <div class="flex flex-col gap-1.5">
    <Label class="text-xs font-semibold text-muted-foreground">
      {m.common_print_multi_up_orientation()}
    </Label>
    <Select type="single" value={config.sheetOrientation} onValueChange={onOrientationChange} {disabled}>
      <SelectTrigger class="h-8 w-full min-w-0 text-xs" {disabled}>
        <span class="min-w-0 flex-1 truncate text-start">
          {config.sheetOrientation === "portrait" ? m.common_print_multi_up_portrait() : m.common_print_multi_up_landscape()}
        </span>
      </SelectTrigger>
      <SelectContent>
        <SelectItem value="portrait">{m.common_print_multi_up_portrait()}</SelectItem>
        <SelectItem value="landscape">{m.common_print_multi_up_landscape()}</SelectItem>
      </SelectContent>
    </Select>
  </div>

  {#if !fullPage}
  <!-- Items per sheet / Forced grid -->
  <div class="flex flex-col gap-1.5">
    <Label class="text-xs font-semibold text-muted-foreground">
      {m.common_print_multi_up_layout_mode()}
    </Label>
    <Select type="single" value={layoutPreset} onValueChange={onLayoutPresetChange} {disabled}>
      <SelectTrigger class="h-8 w-full min-w-0 text-xs" {disabled}>
        <span class="min-w-0 flex-1 truncate text-start">
          {layoutOptions.find((option) => option.value === layoutPreset)?.label}
        </span>
      </SelectTrigger>
      <SelectContent>
        {#each layoutOptions as option (option.value)}
          <SelectItem value={option.value}>{option.label}</SelectItem>
        {/each}
      </SelectContent>
    </Select>

    {#if config.forcedGrid}
      <div class="grid grid-cols-2 gap-2 pt-1">
        <div class="flex flex-col gap-1">
          <Label class="text-[10px] text-muted-foreground">{m.common_print_multi_up_columns()}</Label>
          <Input
            type="number"
            class="h-7 text-xs"
            min={1}
            max={12}
            value={config.forcedGrid.columns}
            oninput={(e) => updateForcedGrid("columns", Number((e.currentTarget as HTMLInputElement).value))}
            {disabled}
          />
        </div>
        <div class="flex flex-col gap-1">
          <Label class="text-[10px] text-muted-foreground">{m.common_print_multi_up_rows()}</Label>
          <Input
            type="number"
            class="h-7 text-xs"
            min={1}
            max={12}
            value={config.forcedGrid.rows}
            oninput={(e) => updateForcedGrid("rows", Number((e.currentTarget as HTMLInputElement).value))}
            {disabled}
          />
        </div>
      </div>
    {/if}

    <div class="flex items-center justify-between gap-2 pt-1 min-w-0">
      <div class="flex flex-col gap-0.5 min-w-0">
        <Label class="text-[11px] font-medium text-muted-foreground">
          {m.common_print_multi_up_scale_to_fit()}
        </Label>
        <span class="text-[9px] text-muted-foreground/70">
          {m.common_print_multi_up_scale_to_fit_desc()}
        </span>
      </div>
      <Switch
        checked={config.scaleToFit ?? true}
        {disabled}
        onCheckedChange={(checked) => {
          config.scaleToFit = checked;
          onConfigChange?.();
        }}
      />
    </div>
  </div>

  <Separator />

  <!-- Gap Settings -->
  <div class="grid grid-cols-2 gap-3">
    <div class="flex flex-col gap-1.5">
      <Label class="text-[10px] text-muted-foreground">{m.common_print_multi_up_gap_horizontal()}</Label>
      <Input
        type="number"
        class="h-7 text-xs"
        min={0}
        max={20}
        step={0.5}
        bind:value={config.gapHorizontalMm}
        oninput={onConfigChange}
        {disabled}
      />
    </div>
    <div class="flex flex-col gap-1.5">
      <Label class="text-[10px] text-muted-foreground">{m.common_print_multi_up_gap_vertical()}</Label>
      <Input
        type="number"
        class="h-7 text-xs"
        min={0}
        max={20}
        step={0.5}
        bind:value={config.gapVerticalMm}
        oninput={onConfigChange}
        {disabled}
      />
    </div>
  </div>

  <!-- Cut Lines -->
  <div class="flex items-center justify-between gap-2 min-w-0">
    <div class="flex flex-col gap-0.5 min-w-0">
      <Label class="text-xs font-semibold text-muted-foreground">
        {m.common_print_multi_up_cut_lines()}
      </Label>
      <span class="text-[9px] text-muted-foreground/70">
        {m.common_print_multi_up_cut_lines_desc()}
      </span>
    </div>
    <Switch
      checked={config.cutLineWidthMm > 0}
      {disabled}
      onCheckedChange={(checked) => {
        config.cutLineWidthMm = checked ? 0.5 : 0;
        onConfigChange?.();
      }}
    />
  </div>

  <!-- Advanced Settings (Accordion) -->
  <Accordion type="single">
    <AccordionItem value="advanced">
      <AccordionTrigger class="text-xs font-medium text-muted-foreground py-2" {disabled}>
        {m.common_print_multi_up_advanced()}
      </AccordionTrigger>
      <AccordionContent>
        <div class="flex flex-col gap-3 pt-2">
          <!-- Fill Order -->
          <div class="flex flex-col gap-1.5">
            <Label class="text-[10px] text-muted-foreground">{m.common_print_multi_up_fill_order()}</Label>
            <Select type="single" value={config.fillOrder} onValueChange={onFillOrderChange} {disabled}>
              <SelectTrigger class="h-7 w-full min-w-0 text-xs" {disabled}>
                <span class="min-w-0 flex-1 truncate text-start">
                  {config.fillOrder === "rtl-ttb" ? m.common_print_multi_up_fill_rtl() : m.common_print_multi_up_fill_ltr()}
                </span>
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="rtl-ttb">{m.common_print_multi_up_fill_rtl()}</SelectItem>
                <SelectItem value="ltr-ttb">{m.common_print_multi_up_fill_ltr()}</SelectItem>
              </SelectContent>
            </Select>
          </div>

          <!-- Center on sheet -->
          <div class="flex items-center justify-between gap-2">
            <Label class="text-[10px] text-muted-foreground">
              {m.common_print_multi_up_center_on_sheet()}
            </Label>
            <Switch
              checked={config.centerOnSheet}
              {disabled}
              onCheckedChange={(checked) => {
                config.centerOnSheet = checked;
                onConfigChange?.();
              }}
            />
          </div>

          <!-- Margins -->
          <div class="flex flex-col gap-1.5">
            <Label class="text-[10px] text-muted-foreground">{m.common_print_multi_up_margins()}</Label>
            <div class="grid grid-cols-2 gap-2">
              <div class="flex flex-col gap-0.5">
                <span class="text-[8px] text-muted-foreground/70">{m.common_print_multi_up_margin_top()}</span>
                <Input type="number" class="h-6 text-[10px]" min={0} max={50} step={1} bind:value={config.sheetMargins.top} oninput={onConfigChange} {disabled} />
              </div>
              <div class="flex flex-col gap-0.5">
                <span class="text-[8px] text-muted-foreground/70">{m.common_print_multi_up_margin_bottom()}</span>
                <Input type="number" class="h-6 text-[10px]" min={0} max={50} step={1} bind:value={config.sheetMargins.bottom} oninput={onConfigChange} {disabled} />
              </div>
              <div class="flex flex-col gap-0.5">
                <span class="text-[8px] text-muted-foreground/70">{m.common_print_multi_up_margin_left()}</span>
                <Input type="number" class="h-6 text-[10px]" min={0} max={50} step={1} bind:value={config.sheetMargins.left} oninput={onConfigChange} {disabled} />
              </div>
              <div class="flex flex-col gap-0.5">
                <span class="text-[8px] text-muted-foreground/70">{m.common_print_multi_up_margin_right()}</span>
                <Input type="number" class="h-6 text-[10px]" min={0} max={50} step={1} bind:value={config.sheetMargins.right} oninput={onConfigChange} {disabled} />
              </div>
            </div>
          </div>
        </div>
      </AccordionContent>
    </AccordionItem>
  </Accordion>
  {/if}
</div>

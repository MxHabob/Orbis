import {
  evaluateCondition,
  evaluateExpression,
  getPages,
  resolvePath,
  type TemplateDocument,
  type TemplateNode,
} from "@docforge/core";
import { useQueries } from "@tanstack/react-query";
import { Image } from "expo-image";
import { Fragment, memo, type ReactNode, useMemo } from "react";
import { Text as NativeText, useWindowDimensions, View } from "react-native";
import QRCode from "react-native-qrcode-svg";
import Svg, { Ellipse, Line, Rect, Text as SvgText } from "react-native-svg";
import { Text } from "@/components/ui/text";
import { useTheme } from "@/hooks/use-theme";
import { api } from "@/lib/api/client";
import { queryKeys } from "@/lib/api/query-keys";
import type { OrgDto, StudentDto, TemplateDto } from "@/lib/api/types";
import { useI18n } from "@/lib/i18n";

type TemplateContext = Record<string, unknown>;

function interpolate(value: string, context: TemplateContext): string {
  const trimmed = value.trim();
  if (!trimmed) return "";
  if (trimmed.startsWith("$") && !trimmed.includes("{{")) {
    const resolved = resolvePath(context, trimmed.slice(1));
    return resolved == null ? "" : String(resolved);
  }
  const evaluated = evaluateExpression(value, context);
  // Clean up unresolved `default:$...` expressions if the fallback variable was empty
  return evaluated.replace(/\$org\.\w+/g, "").trim();
}

function resolveColor(
  raw: unknown,
  context: TemplateContext,
  fallback: string,
): string {
  if (raw == null || raw === "") return fallback;
  const str = String(raw);
  const resolved =
    str.includes("{{") || str.startsWith("$") ? interpolate(str, context) : str;
  if (!resolved || resolved.includes("{{") || resolved.startsWith("$")) {
    return fallback;
  }
  return resolved;
}

function getProps(node: TemplateNode): Record<string, unknown> {
  return "props" in node && node.props
    ? (node.props as Record<string, unknown>)
    : {};
}

function getPosition(
  node: TemplateNode,
  pageWidth: number,
  pageHeight: number,
): { x: number; y: number; width: number; height: number } {
  const props = getProps(node);
  const position =
    (props.position as
      | Record<string, number | string | undefined>
      | undefined) ??
    (
      node as unknown as {
        position?: Record<string, number | string | undefined>;
      }
    ).position;
  const size = (
    value: number | string | undefined,
    total: number,
    fallback: number,
  ) => {
    if (typeof value === "string" && value.endsWith("%")) {
      return (Number.parseFloat(value) / 100) * total;
    }
    const parsed = typeof value === "number" ? value : Number(value);
    return Number.isFinite(parsed) && parsed > 0 ? parsed : fallback;
  };

  return {
    x: Number(position?.x) || 0,
    y: Number(position?.y) || 0,
    width: size(
      position?.width ?? (props.width as number | string | undefined),
      pageWidth,
      pageWidth,
    ),
    height: size(
      position?.height ?? (props.height as number | string | undefined),
      pageHeight,
      Number(props.fontSize) > 0 ? Number(props.fontSize) * 0.53 : 8,
    ),
  };
}

function sortNodesForRender(nodes: TemplateNode[]): TemplateNode[] {
  return [...nodes].sort((left, right) => {
    const leftProps = getProps(left);
    const rightProps = getProps(right);
    const leftLayer =
      left.type === "Image" && leftProps.layer === "background" ? -1 : 0;
    const rightLayer =
      right.type === "Image" && rightProps.layer === "background" ? -1 : 0;
    if (leftLayer !== rightLayer) {
      return leftLayer - rightLayer;
    }
    return (left.zIndex ?? 0) - (right.zIndex ?? 0);
  });
}

function resolveTextAlign(
  props: Record<string, unknown>,
  context: TemplateContext,
): "left" | "center" | "right" {
  if (props.textAlign === "center") return "center";
  if (props.textAlign === "right") return "right";
  if (props.textAlign === "left") return "left";
  const isRtl =
    props.direction !== undefined
      ? props.direction === "rtl"
      : context.locale === "ar";
  if (props.textAlign === "end") return isRtl ? "left" : "right";
  if (props.textAlign === "start") return isRtl ? "right" : "left";
  return isRtl ? "right" : "left";
}

function renderNode(
  node: TemplateNode,
  document: TemplateDocument,
  context: TemplateContext,
  pageWidth: number,
  pageHeight: number,
  cardWidth: number,
  assets: Record<string, string>,
  parentX = 0,
  parentY = 0,
): ReactNode {
  if (node.visible === false) return null;

  const props = {
    ...(node.styleRef ? document.styles?.[node.styleRef]?.props : {}),
    ...getProps(node),
  };
  const { x, y, width, height } = getPosition(node, pageWidth, pageHeight);
  const positionX = parentX + x;
  const positionY = parentY + y;
  const scale = cardWidth / pageWidth; // px per mm
  const opacity = node.opacity ?? 1;
  const rotation = node.rotation ?? Number(props.rotation) ?? 0;

  const boxStyle = {
    position: "absolute" as const,
    left: positionX * scale,
    top: positionY * scale,
    width: width * scale,
    height: height * scale,
    opacity,
    transform: rotation ? [{ rotate: `${rotation}deg` }] : undefined,
  };

  if (node.type === "ComponentRef") {
    const refId = String(props.componentId ?? props.componentRef ?? "");
    const componentsMap = (
      document as unknown as {
        components?: Record<string, { children?: TemplateNode[] }>;
      }
    ).components;
    const compChildren = refId ? componentsMap?.[refId]?.children : undefined;
    if (!Array.isArray(compChildren)) return null;
    return (
      <View key={node.id} pointerEvents="none" style={boxStyle}>
        {sortNodesForRender(compChildren).map((child) =>
          renderNode(
            child,
            document,
            context,
            pageWidth,
            pageHeight,
            cardWidth,
            assets,
            0,
            0,
          ),
        )}
      </View>
    );
  }

  if (node.type === "Conditional") {
    const condition = String(props.condition ?? "");
    const branches = evaluateCondition(condition, context)
      ? node.children
      : (node.elseChildren ?? []);
    return (
      <Fragment key={node.id}>
        {sortNodesForRender(branches).map((child) =>
          renderNode(
            child,
            document,
            context,
            pageWidth,
            pageHeight,
            cardWidth,
            assets,
            positionX,
            positionY,
          ),
        )}
      </Fragment>
    );
  }

  if (
    node.type === "Frame" ||
    node.type === "Grid" ||
    node.type === "Header" ||
    node.type === "Footer" ||
    node.type === "Page" ||
    node.type === "Repeater"
  ) {
    const children =
      node.type === "Repeater"
        ? (() => {
            const rows = resolvePath(context, String(props.dataSource ?? ""));
            if (!Array.isArray(rows)) return [];
            return rows
              .slice(0, Number(props.limit) || rows.length)
              .flatMap((row, index) => {
                const childContext = {
                  ...context,
                  [String(props.itemVariable ?? "item")]: row,
                  ...(props.indexVariable
                    ? { [String(props.indexVariable)]: index }
                    : {}),
                };
                return node.children.map((child) => ({
                  node: child,
                  context: childContext,
                }));
              });
          })()
        : node.children.map((child) => ({ node: child, context }));

    const bg = props.backgroundColor
      ? resolveColor(props.backgroundColor, context, "transparent")
      : "transparent";
    const borderCol = props.borderColor
      ? resolveColor(props.borderColor, context, "transparent")
      : "transparent";

    return (
      <View
        key={node.id}
        pointerEvents="none"
        style={[
          boxStyle,
          node.type === "Frame" && {
            backgroundColor: bg,
            borderColor: borderCol,
            borderWidth: Number(props.borderWidth ?? 0) * scale,
            borderRadius: Number(props.borderRadius ?? 0) * scale,
            overflow: "hidden",
          },
        ]}
      >
        {children.map(({ node: child, context: childContext }) =>
          renderNode(
            child,
            document,
            childContext,
            pageWidth,
            pageHeight,
            cardWidth,
            assets,
            0,
            0,
          ),
        )}
      </View>
    );
  }

  if (node.type === "QRCode") {
    const value = interpolate(String(props.data ?? ""), context);
    if (!value) return null;
    const qrSize = Math.max(1, Math.round(Math.min(width, height) * scale));
    return (
      <View
        key={node.id}
        pointerEvents="none"
        style={[boxStyle, { alignItems: "center", justifyContent: "center" }]}
      >
        <QRCode
          value={value}
          size={qrSize}
          color={resolveColor(props.color, context, "#000000")}
          backgroundColor={resolveColor(
            props.backgroundColor,
            context,
            "#ffffff",
          )}
          ecl={
            (props.errorCorrection as "L" | "M" | "Q" | "H" | undefined) ?? "M"
          }
          quietZone={Number(props.quietZone ?? 1)}
          logo={
            props.logoAssetRef && assets[String(props.logoAssetRef)]
              ? { uri: assets[String(props.logoAssetRef)] }
              : undefined
          }
        />
      </View>
    );
  }

  if (node.type === "Shape") {
    const fill = resolveColor(
      props.fill ?? props.fillColor,
      context,
      "transparent",
    );
    const stroke = resolveColor(
      props.stroke ?? props.strokeColor,
      context,
      "transparent",
    );
    const strokeWidth = Number(props.strokeWidth ?? 0) * scale;
    const shapeType = props.shapeType ?? props.shape;

    if (shapeType === "circle" || shapeType === "ellipse") {
      return (
        <View key={node.id} pointerEvents="none" style={boxStyle}>
          <Svg width="100%" height="100%" viewBox={`0 0 ${width} ${height}`}>
            <Ellipse
              cx={width / 2}
              cy={height / 2}
              rx={width / 2}
              ry={height / 2}
              fill={fill}
              stroke={stroke}
              strokeWidth={Number(props.strokeWidth ?? 0)}
            />
          </Svg>
        </View>
      );
    }

    if (shapeType === "line") {
      return (
        <View key={node.id} pointerEvents="none" style={boxStyle}>
          <Svg width="100%" height="100%" viewBox={`0 0 ${width} ${height}`}>
            <Line
              x1={0}
              y1={height / 2}
              x2={width}
              y2={height / 2}
              stroke={stroke === "transparent" ? "#000000" : stroke}
              strokeWidth={Number(props.strokeWidth ?? 1)}
            />
          </Svg>
        </View>
      );
    }

    return (
      <View
        key={node.id}
        pointerEvents="none"
        style={[
          boxStyle,
          {
            backgroundColor: fill,
            borderColor: stroke,
            borderWidth: strokeWidth,
            borderRadius: Number(props.borderRadius ?? 0) * scale,
          },
        ]}
      />
    );
  }

  if (node.type === "Image") {
    const resolvedUri =
      (typeof props.assetRef === "string"
        ? assets[props.assetRef]
        : undefined) ||
      interpolate(String(props.expression ?? props.src ?? ""), context);
    if (!resolvedUri) return null;
    const radius =
      Number(
        props.borderRadius ??
          (props.rounded === "full" || props.shape === "circle"
            ? Math.min(width, height) / 2
            : 0),
      ) * scale;
    return (
      <View
        key={node.id}
        pointerEvents="none"
        style={[
          boxStyle,
          {
            borderRadius: radius,
            overflow: "hidden",
          },
        ]}
      >
        <Image
          source={{ uri: resolvedUri }}
          contentFit={
            props.fit === "cover"
              ? "cover"
              : props.fit === "fill"
                ? "fill"
                : "contain"
          }
          style={{ width: "100%", height: "100%" }}
        />
      </View>
    );
  }

  if (node.type === "Text") {
    const rawText = interpolate(String(props.content ?? ""), context);
    const displayText =
      props.textTransform === "uppercase"
        ? rawText.toUpperCase()
        : props.textTransform === "lowercase"
          ? rawText.toLowerCase()
          : rawText;
    const fontSizePt = Number(props.fontSize ?? 12);
    const fontSizePx = Math.max(7, fontSizePt * 0.3528 * scale);
    const lineHeightMultiplier = Number(props.lineHeight ?? 1.25);
    const textAlign = resolveTextAlign(props, context);
    const bgColor = props.backgroundColor
      ? resolveColor(props.backgroundColor, context, "transparent")
      : undefined;

    const textDirection = (
      props.direction !== undefined
        ? props.direction === "rtl"
        : context.locale === "ar"
    )
      ? "rtl"
      : "ltr";
    return (
      <View
        key={node.id}
        pointerEvents="none"
        style={[
          boxStyle,
          {
            justifyContent: "center",
            backgroundColor: bgColor,
            borderRadius: Number(props.borderRadius ?? 0) * scale,
            direction: textDirection,
          },
        ]}
      >
        <NativeText
          style={{
            width: "100%",
            color: resolveColor(props.color, context, "#111827"),
            fontSize: fontSizePx,
            lineHeight: fontSizePx * lineHeightMultiplier,
            fontWeight:
              props.fontWeight === "bold" || Number(props.fontWeight) >= 700
                ? "700"
                : props.fontWeight === "semibold" ||
                    Number(props.fontWeight) >= 600
                  ? "600"
                  : "400",
            fontStyle: props.fontStyle === "italic" ? "italic" : "normal",
            textAlign,
            writingDirection: textDirection,
            textDecorationLine:
              props.textDecoration === "underline"
                ? "underline"
                : props.textDecoration === "line-through"
                  ? "line-through"
                  : "none",
          }}
        >
          {displayText}
        </NativeText>
      </View>
    );
  }

  if (node.type === "Separator") {
    const color = resolveColor(props.color, context, "#d1d5db");
    const thickness = Math.max(1, Number(props.thickness ?? 0.5) * scale);
    const isVertical = props.direction === "vertical";
    return (
      <View
        key={node.id}
        pointerEvents="none"
        style={[
          boxStyle,
          {
            justifyContent: "center",
            alignItems: "center",
          },
        ]}
      >
        <View
          style={{
            backgroundColor: color,
            width: isVertical ? thickness : "100%",
            height: isVertical ? "100%" : thickness,
          }}
        />
      </View>
    );
  }

  if (node.type === "Barcode") {
    const rawCode = interpolate(
      String(props.data ?? props.value ?? ""),
      context,
    );
    if (!rawCode) return null;
    const barColor = resolveColor(props.color, context, "#000000");
    const showLabel = props.showText !== false && props.showValue !== false;
    const labelHeight = showLabel ? Math.min(height * 0.28, 3.5) : 0;
    const barsHeight = Math.max(2, height - labelHeight);
    const modules: number[] = [];
    for (let i = 0; i < rawCode.length; i++) {
      const code = rawCode.charCodeAt(i);
      modules.push(
        ((code >> 4) & 3) + 1,
        ((code >> 2) & 3) + 1,
        (code & 3) + 1,
      );
    }
    const totalUnits = modules.reduce((sum, u) => sum + u, 0) || 1;
    const unitW = width / totalUnits;
    let cursorX = 0;
    const bars: ReactNode[] = [];
    modules.forEach((units, idx) => {
      const w = units * unitW;
      if (idx % 2 === 0) {
        bars.push(
          <Rect
            key={`b-${idx}`}
            x={cursorX}
            y={0}
            width={w}
            height={barsHeight}
            fill={barColor}
          />,
        );
      }
      cursorX += w;
    });

    return (
      <View key={node.id} pointerEvents="none" style={boxStyle}>
        <Svg width="100%" height="100%" viewBox={`0 0 ${width} ${height}`}>
          {bars}
          {showLabel ? (
            <SvgText
              x={width / 2}
              y={height - 0.5}
              fill={barColor}
              fontSize={Math.max(2, labelHeight * 0.78)}
              textAnchor="middle"
            >
              {rawCode}
            </SvgText>
          ) : null}
        </Svg>
      </View>
    );
  }

  if (node.type === "Watermark") {
    const wmOpacity = Number(props.opacity ?? 0.15);
    if (props.watermarkType === "image") {
      const resolvedUri =
        (typeof props.assetRef === "string"
          ? assets[props.assetRef]
          : undefined) ||
        interpolate(String(props.expression ?? props.src ?? ""), context);
      if (!resolvedUri) return null;
      return (
        <View
          key={node.id}
          pointerEvents="none"
          style={[boxStyle, { opacity: wmOpacity }]}
        >
          <Image
            source={{ uri: resolvedUri }}
            contentFit="contain"
            style={{ width: "100%", height: "100%" }}
          />
        </View>
      );
    }

    const text = interpolate(String(props.text ?? ""), context);
    if (!text) return null;
    return (
      <View
        key={node.id}
        pointerEvents="none"
        style={[
          boxStyle,
          {
            alignItems: "center",
            justifyContent: "center",
            opacity: wmOpacity,
          },
        ]}
      >
        <Text
          style={{
            color: resolveColor(props.color, context, "#94a3b8"),
            fontSize: Math.max(
              8,
              Number(props.fontSize ?? 12) * 0.3528 * scale,
            ),
            textAlign: "center",
          }}
        >
          {text}
        </Text>
      </View>
    );
  }

  return null;
}

function getPageDimensions(template: TemplateDto, document: TemplateDocument) {
  const pageSetup = document.meta?.pageSetup;
  const preset =
    template.page_size?.toUpperCase() ?? pageSetup?.size?.toUpperCase();
  let width = template.page_width_mm ?? pageSetup?.width ?? 210;
  let height = template.page_height_mm ?? pageSetup?.height ?? 297;
  if (preset === "ID_CARD") {
    width = 85.6;
    height = 53.98;
  } else if (preset === "BADGE") {
    width = 90;
    height = 60;
  }

  if (template.orientation === "landscape" && height > width) {
    [width, height] = [height, width];
  } else if (template.orientation === "portrait" && width > height) {
    [width, height] = [height, width];
  }
  return { width, height };
}

export interface DigitalIdEmployeeProfile {
  id?: string;
  name: string;
  name_ar?: string | null;
  code?: string | null;
  email?: string | null;
  phone?: string | null;
  job_title?: string | null;
  department?: string | null;
  avatar_url?: string | null;
  photo_url?: string | null;
}

export const DigitalIdTemplate = memo(function DigitalIdTemplate({
  template,
  document,
  student,
  employee,
  organization,
  isArabic,
}: {
  template: TemplateDto;
  document: TemplateDocument;
  student?: StudentDto;
  employee?: DigitalIdEmployeeProfile;
  organization?: OrgDto | null;
  isArabic: boolean;
}) {
  const { t } = useI18n();
  const theme = useTheme();
  const { width: windowWidth } = useWindowDimensions();
  const dimensions = getPageDimensions(template, document);
  const cardWidth = Math.min(windowWidth - 40, 420);
  const cardHeight = (cardWidth * dimensions.height) / dimensions.width;
  const localizedOrganizationName = isArabic
    ? organization?.name_ar || organization?.name
    : organization?.name || organization?.name_ar;

  const referencedAssets = useMemo(
    () =>
      Object.entries(document.assets ?? {})
        .map(([reference, asset]) => ({
          reference,
          id: asset.assetId,
        }))
        .filter(({ id }) => Boolean(id)),
    [document.assets],
  );
  const assetQueries = useQueries({
    queries: referencedAssets.map(({ id }) => ({
      queryKey: queryKeys.storage.presignedUrl(id),
      queryFn: async () => {
        const response = await api.getAccessUrl({
          path: { id },
          body: { expires_in_seconds: 900 },
          throwOnError: true,
        });
        let data: unknown = response;
        while (typeof data === "object" && data !== null && "data" in data) {
          data = data.data;
        }
        if (
          typeof data !== "object" ||
          data === null ||
          !("url" in data) ||
          typeof data.url !== "string"
        ) {
          throw new Error("The template asset URL response was invalid.");
        }
        return data.url;
      },
      staleTime: 10 * 60 * 1000,
    })),
  });
  const resolvedAssets = useMemo(() => {
    const assets: Record<string, string> = {};
    referencedAssets.forEach(({ reference }, index) => {
      const url = assetQueries[index]?.data;
      if (url) assets[reference] = url;
    });
    return assets;
  }, [assetQueries, referencedAssets]);

  const context = useMemo<TemplateContext>(() => {
    const orgRecord = (organization ?? {}) as Record<string, unknown>;
    const org = {
      ...orgRecord,
      name: localizedOrganizationName ?? "",
      name_ar: organization?.name_ar ?? localizedOrganizationName ?? "",
      name_en: organization?.name ?? "",
      primary_color:
        (typeof orgRecord.primary_color === "string" &&
        orgRecord.primary_color.trim()
          ? orgRecord.primary_color
          : undefined) ?? theme.primary,
      logo_url:
        (typeof orgRecord.logo_url === "string" ? orgRecord.logo_url : "") ??
        "",
      phone: (typeof orgRecord.phone === "string" ? orgRecord.phone : "") ?? "",
    };
    const value: TemplateContext = {
      ...(student
        ? {
            student: {
              ...student,
              name: isArabic
                ? student.name_ar || student.full_name
                : student.display_name || student.full_name,
              name_ar: student.name_ar || student.full_name,
              avatar: student.avatar_url ?? "",
              avatarUrl: student.avatar_url ?? "",
              photo_url: student.avatar_url ?? "",
              studentNumber: student.student_number ?? "",
              nationalId: student.national_id ?? "",
            },
          }
        : null),
      ...(employee
        ? {
            employee: {
              ...employee,
              name: isArabic
                ? employee.name_ar || employee.name
                : employee.name,
              name_ar: employee.name_ar || employee.name,
              code: employee.code ?? "",
              job_title: employee.job_title ?? "",
              jobTitle: employee.job_title ?? "",
              department: employee.department ?? "",
              email: employee.email ?? "",
              phone: employee.phone ?? "",
              avatar: employee.avatar_url ?? "",
              avatarUrl: employee.avatar_url ?? "",
              photo_url: employee.photo_url ?? employee.avatar_url ?? "",
            },
          }
        : null),
      org,
      $org: org,
      organization: org,
      assets: resolvedAssets,
      locale: isArabic ? "ar" : "en",
    };
    for (const [key, definition] of Object.entries(document.variables ?? {})) {
      const source = definition.source.replace(/^\$/, "");
      const resolved =
        source === "computed" && definition.expression
          ? evaluateExpression(definition.expression, value)
          : resolvePath(value, source);
      value[key] = resolved ?? definition.defaultValue ?? "";
    }
    return value;
  }, [
    document.variables,
    employee,
    isArabic,
    localizedOrganizationName,
    organization,
    resolvedAssets,
    student,
    theme.primary,
  ]);

  const pages = getPages(document);
  const assetLoadFailed = assetQueries.some(
    (query: { isError: boolean }) => query.isError,
  );

  return (
    <View className="w-full items-center gap-four">
      {pages.map((page, pageIndex) => {
        const pageProps =
          "props" in page
            ? (page.props as Record<string, unknown> | undefined)
            : undefined;
        const backgroundColor = resolveColor(
          pageProps?.backgroundColor ?? document.theme?.secondaryColor,
          context,
          "#ffffff",
        );

        return (
          <View
            key={page.id ?? `page-${pageIndex}`}
            accessibilityLabel={
              isArabic ? template.name_ar || template.name : template.name
            }
            className="overflow-hidden rounded-xl border border-border"
            style={{
              width: cardWidth,
              height: cardHeight,
              maxWidth: "100%",
              backgroundColor,
              direction: "ltr",
            }}
          >
            {sortNodesForRender(page.children).map((node) =>
              renderNode(
                node,
                document,
                context,
                dimensions.width,
                dimensions.height,
                cardWidth,
                resolvedAssets,
              ),
            )}

            {pageIndex === 0 && assetLoadFailed ? (
              <View className="absolute inset-x-0 bottom-0 bg-background/90 px-two py-one">
                <Text className="text-center text-[10px] text-destructive">
                  {t("digital_id_assets_error")}
                </Text>
              </View>
            ) : null}
          </View>
        );
      })}
    </View>
  );
});

<!-- @component Classroom messages and participants. The footer stays accessible at all window sizes. -->
<script lang="ts">
import { tick, untrack } from "svelte";
import { ChatBubble, Users, XMark, ArrowUpCircle, Mic } from "@orbis/icons";
import { Button } from "@orbis/ui/button";
import * as m from "#lib/paraglide/messages";

let {
  tab,
  participants,
  messages,
  raised,
  draft = $bindable(),
  onSend,
  sending,
  online,
  onTab,
  onClose,
}: {
  tab: "chat" | "participants";
  participants: {
    identity: string;
    name: string;
    isLocal: boolean;
    isSpeaking: boolean;
    micOn: boolean;
  }[];
  raised: string[];
  messages: {
    id: string;
    sender: string;
    text: string;
    at: string;
    mine: boolean;
  }[];
  draft: string;
  sending: boolean;
  online: boolean;
  onSend: (text: string) => Promise<boolean>;
  onTab: (tab: "chat" | "participants") => void;
  onClose: () => void;
} = $props();

let history = $state<HTMLDivElement>();
let readingHistory = $state(false);
let unread = $state(0);
let input = $state<HTMLTextAreaElement>();

function scrollToLatest() {
  if (!history) return;
  history.scrollTop = history.scrollHeight;
  readingHistory = false;
  unread = 0;
}

function trackScroll(event: Event & { currentTarget: HTMLDivElement }) {
  const el = event.currentTarget;
  readingHistory = el.scrollHeight - el.scrollTop - el.clientHeight > 40;
  if (!readingHistory) unread = 0;
}

let previousId: string | undefined;
$effect(() => {
  const last = messages.at(-1);
  if (tab !== "chat") {
    previousId = undefined;
    readingHistory = false;
    unread = 0;
    return;
  }
  if (!history || !last || last.id === previousId) return;
  previousId = last.id;
  if (untrack(() => readingHistory) && !last.mine)
    unread = untrack(() => unread) + 1;
  else void tick().then(scrollToLatest);
});

$effect(() => {
  if (tab === "chat" && input && online) input.focus({ preventScroll: true });
});

async function submit() {
  const original = draft;
  if (!original.trim() || sending || !online) return;
  if (await onSend(original.trim())) {
    if (draft === original) draft = "";
    input?.focus({ preventScroll: true });
  }
}
</script>

<aside class="panel flex min-h-0 min-w-0 flex-col border-s border-border bg-card" aria-label={m.live_chat_title()}>
  <div class="flex shrink-0 items-center gap-1 border-b border-border px-2 py-2">
    <Button size="sm" variant={tab === "chat" ? "secondary" : "ghost"} aria-pressed={tab === "chat"} onclick={() => onTab("chat")}>
      <ChatBubble size={16}/>{m.live_messages_label()}
    </Button>
    <Button size="sm" variant={tab === "participants" ? "secondary" : "ghost"} aria-pressed={tab === "participants"} title={m.live_participants_label()} aria-label={m.live_participants_label()} onclick={() => onTab("participants")}>
      <Users size={16}/>{participants.length}
    </Button>
    <Button variant="ghost" size="icon" class="ms-auto shrink-0" aria-label={m.live_close()} title={m.live_close()} onclick={onClose}>
      <XMark size={18}/>
    </Button>
  </div>

  {#if tab === "participants"}
    <ul class="min-h-0 flex-1 overflow-y-auto px-3 py-1">
      {#each participants as person (person.identity)}
        <li class="flex items-center gap-2 border-b border-border/50 py-3 text-sm last:border-none">
          <span class="size-2 shrink-0 rounded-full {person.isSpeaking ? 'bg-success' : 'bg-muted-foreground/40'}"></span>
          <bdi class="min-w-0 flex-1 truncate">{person.name} {person.isLocal ? `(${m.live_me()})` : ""}</bdi>
          {#if raised.includes(person.identity)}<span class="text-primary" title={m.live_raise_hand()}><ArrowUpCircle size={18}/></span>{/if}
          <span class={person.micOn ? "text-foreground" : "off text-muted-foreground"} title={person.micOn ? m.live_mic() : m.live_mute()}><Mic size={17}/></span>
        </li>
      {/each}
    </ul>
  {:else}
    <div class="relative flex min-h-0 flex-1 flex-col">
      <div class="min-h-0 flex-1 overflow-y-auto overscroll-contain p-3" bind:this={history} onscroll={trackScroll} role="log" aria-label={m.live_messages_label()}>
        <div class="flex min-h-full flex-col justify-end gap-2">
          {#each messages as item (item.id)}
            <div class="max-w-[88%] rounded-2xl px-3 py-2 text-sm {item.mine ? 'self-end rounded-ee-sm bg-primary text-primary-foreground' : 'self-start rounded-es-sm bg-muted text-foreground'}">
              {#if !item.mine}<bdi class="block truncate text-xs font-semibold text-primary">{item.sender}</bdi>{/if}
              <p dir="auto" class="whitespace-pre-wrap leading-relaxed [overflow-wrap:anywhere]">{item.text}</p>
              <time class="block text-end text-[11px] tabular-nums opacity-80">{item.at}</time>
            </div>
          {:else}
            <div class="my-auto flex flex-col items-center gap-2 py-6 text-center text-sm text-muted-foreground">
              <ChatBubble size={26} />{m.live_no_messages()}
            </div>
          {/each}
        </div>
      </div>
      {#if unread}
        <Button class="absolute bottom-2 self-center rounded-full shadow-sm" size="sm" onclick={scrollToLatest}>{m.live_new_messages()} ({unread})</Button>
      {/if}
    </div>
    <form class="flex shrink-0 items-end gap-2 border-t border-border p-3" onsubmit={(event) => { event.preventDefault(); void submit(); }}>
      <textarea bind:this={input} bind:value={draft} rows="1" dir="auto" aria-label={m.live_chat_placeholder()} placeholder={m.live_chat_placeholder()}
        class="max-h-28 min-h-10 min-w-0 flex-1 resize-none overflow-y-auto rounded-2xl border border-input bg-background px-3 py-2 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring [field-sizing:content]"
        onkeydown={(event) => {
          if (event.key === "Enter" && !event.shiftKey && !event.isComposing) {
            event.preventDefault();
            void submit();
          }
        }}
      ></textarea>
      <Button type="submit" size="icon" class="size-10 rounded-full" aria-label={m.live_send()} title={m.live_send()} disabled={!online || !draft.trim() || sending}>
        <ArrowUpCircle size={22}/>
      </Button>
    </form>
  {/if}
</aside>

<style>
  .panel { inline-size: clamp(17rem, 29%, 23rem); flex: none; }
  @container classroom (max-width: 43rem) {
    .panel { position: absolute; inset-block: 0; inset-inline-end: 0; z-index: 5; inline-size: min(100%, 22rem); box-shadow: 0 0 24px #0002; }
  }
  .off { position: relative; }
  .off::after { content: ""; position: absolute; inset-inline: 0; top: 48%; height: 1.5px; transform: rotate(-45deg); background: currentColor; }
</style>

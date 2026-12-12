import { Component, type ReactNode } from "react";

import { errorMessage } from "#lib/errors";
import { Button } from "@dbee/ui/components/button";
import {
  Empty,
  EmptyContent,
  EmptyDescription,
  EmptyHeader,
  EmptyTitle,
} from "@dbee/ui/components/empty";

import { useMessages } from "../../stores/locale";

function Failure({ error, retry }: { error: unknown; retry: () => void }) {
  const t = useMessages();
  return (
    <Empty role="alert">
      <EmptyHeader>
        <EmptyTitle>{t.tabs.failure.title}</EmptyTitle>
        <EmptyDescription>{t.tabs.failure.description}</EmptyDescription>
        <EmptyDescription className="break-all select-text">{errorMessage(error)}</EmptyDescription>
      </EmptyHeader>
      <EmptyContent>
        <Button onClick={retry}>{t.common.retry}</Button>
      </EmptyContent>
    </Empty>
  );
}

type State = { failed: { error: unknown } | null };

/**
 * Keeps an error of one view inside it: without this, React removes the whole
 * interface. Give it the key of the view, so another one starts without the error.
 */
export class ViewBoundary extends Component<{ children: ReactNode }, State> {
  override state: State = { failed: null };

  // Only a class can catch what its children throw while rendering.
  static getDerivedStateFromError(error: unknown): State {
    return { failed: { error } };
  }

  override render() {
    const { failed } = this.state;
    if (!failed) return this.props.children;
    return <Failure error={failed.error} retry={() => this.setState({ failed: null })} />;
  }
}

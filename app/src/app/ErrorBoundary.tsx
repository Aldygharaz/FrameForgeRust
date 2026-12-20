import { Component, type ErrorInfo, type ReactNode } from 'react';
import { api } from '../lib/tauri';

interface ErrorBoundaryProps {
  children: ReactNode;
}

interface ErrorBoundaryState {
  hasError: boolean;
}

export class ErrorBoundary extends Component<ErrorBoundaryProps, ErrorBoundaryState> {
  state: ErrorBoundaryState = { hasError: false };

  static getDerivedStateFromError(): ErrorBoundaryState {
    return { hasError: true };
  }

  componentDidCatch(error: Error, info: ErrorInfo): void {
    console.error('Unhandled render error:', error, info.componentStack);
  }

  private handleReload = () => {
    window.location.reload();
  };

  private handleOpenLogs = () => {
    api.openLogFolder().catch((err) => {
      console.error('Failed to open log folder:', err);
    });
  };

  render(): ReactNode {
    if (!this.state.hasError) {
      return this.props.children;
    }

    return (
      <div className="flex h-full w-full items-center justify-center bg-canvas p-8 text-text select-none">
        <div className="flex max-w-[420px] flex-col items-center gap-4 rounded-[12px] border border-line bg-raised p-7 text-center">
          <p className="m-0 font-display text-[18px] font-medium text-text">
            Something went wrong in this screen.
          </p>
          <div className="flex items-center gap-2.5 pt-1">
            <button
              type="button"
              onClick={this.handleReload}
              className="h-9 rounded-[10px] bg-ivory px-4 text-[13px] font-medium text-ivory-ink transition-opacity hover:opacity-90 cursor-pointer"
            >
              Reload
            </button>
            <button
              type="button"
              onClick={this.handleOpenLogs}
              className="h-9 rounded-[10px] border border-line bg-transparent px-4 text-[13px] font-medium text-text-soft transition-colors hover:bg-bg hover:text-text cursor-pointer"
            >
              Open log folder
            </button>
          </div>
        </div>
      </div>
    );
  }
}

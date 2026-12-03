import React from "react";
import { AlertTriangle, RotateCcw } from "lucide-react";

interface ErrorBoundaryProps {
  title?: string;
  resetKey?: string | number;
  onReset?: () => void;
  children: React.ReactNode;
}

interface ErrorBoundaryState {
  hasError: boolean;
  message: string;
}

export class ErrorBoundary extends React.Component<ErrorBoundaryProps, ErrorBoundaryState> {
  constructor(props: ErrorBoundaryProps) {
    super(props);
    this.state = { hasError: false, message: "" };
  }

  static getDerivedStateFromError(error: unknown): ErrorBoundaryState {
    const msg =
      error instanceof Error
        ? error.message || "Unexpected rendering error"
        : typeof error === "string"
        ? error
        : "Unexpected rendering error";
    return { hasError: true, message: msg.slice(0, 240) };
  }

  componentDidUpdate(prevProps: ErrorBoundaryProps) {
    if (this.state.hasError && prevProps.resetKey !== this.props.resetKey) {
      this.setState({ hasError: false, message: "" });
    }
  }

  componentDidCatch(error: unknown, info: React.ErrorInfo) {
    // Keep console telemetry concise for diagnostics without crashing sibling views
    if (typeof console !== "undefined" && console.error) {
      console.error("[AETHER ErrorBoundary]", this.props.title || "View", error, info?.componentStack);
    }
  }

  render() {
    if (!this.state.hasError) {
      return this.props.children;
    }

    return (
      <div className="error-boundary-wrap" role="alert">
        <div className="error-boundary-card">
          <div className="error-boundary-head">
            <AlertTriangle size={16} color="#fbbf24" />
            <span>{(this.props.title || "AETHER MODULE").toUpperCase()} // SAFE RECOVERY</span>
          </div>
          <div className="error-boundary-msg">
            {this.state.message || "A visual subsystem hit a transient error and was safely isolated."}
          </div>
          <div style={{ display: "flex", gap: 8, marginTop: 10 }}>
            <button
              type="button"
              className="btn active"
              onClick={() => this.setState({ hasError: false, message: "" })}
            >
              <RotateCcw size={12} /> Retry
            </button>
            {this.props.onReset && (
              <button
                type="button"
                className="btn amber"
                onClick={() => {
                  this.setState({ hasError: false, message: "" });
                  this.props.onReset?.();
                }}
              >
                Return to Core
              </button>
            )}
          </div>
        </div>
      </div>
    );
  }
}

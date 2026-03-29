import * as React from "react";

export function Button(props: any) {
  return <button onClick={() => alert("Auto Claude!")}>{props.children}</button>;
}

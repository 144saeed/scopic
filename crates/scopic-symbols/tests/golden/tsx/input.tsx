import React from "react";

export interface Props {
  title: string;
}

export const Card = ({ title }: Props) => <div className="card">{title}</div>;

export function List(props: { items: string[] }) {
  return (
    <ul>
      {props.items.map((i) => (
        <li key={i}>{i}</li>
      ))}
    </ul>
  );
}

class Legacy extends React.Component<Props> {
  render() {
    return <span>{this.props.title}</span>;
  }
}

import React from "react";
import { screen } from "@testing-library/react";
import { installerRender } from "~/test-utils";
import { useAppForm } from "~/hooks/form";
import { defaultOptions } from "./fields";
import EapFields from "./EapFields";

function TestForm() {
  const form = useAppForm({ ...defaultOptions });

  return (
    <form.AppForm>
      <EapFields form={form} />
    </form.AppForm>
  );
}

describe("EapFields", () => {
  it("offers the inner authentication methods of the selected EAP method", async () => {
    const { user } = installerRender(<TestForm />);
    expect(screen.getByLabelText("Authentication")).toHaveTextContent("PEAP");
    const innerAuth = screen.getByLabelText("Inner authentication");
    expect(innerAuth).toHaveTextContent("MSCHAPv2");
    await user.click(innerAuth);
    screen.getByRole("option", { name: "GTC" });
    expect(screen.queryByRole("option", { name: "PAP" })).toBeNull();
  });

  it("selects the default inner authentication when the EAP method changes", async () => {
    const { user } = installerRender(<TestForm />);
    await user.click(screen.getByLabelText("Authentication"));
    await user.click(screen.getByRole("option", { name: "TTLS" }));
    expect(screen.getByLabelText("Inner authentication")).toHaveTextContent("PAP");
  });

  it("marks the anonymous identity as optional", () => {
    installerRender(<TestForm />);
    screen.getByLabelText("Anonymous identity (optional)");
  });
});

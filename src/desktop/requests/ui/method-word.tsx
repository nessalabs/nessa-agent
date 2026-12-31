export const MethodWord = ({ method }: { method: string }) => (
  <span className="requests-method" data-method={method.toUpperCase()}>
    {method.toUpperCase()}
  </span>
)

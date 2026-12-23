macro_rules! cloud_params {
    ($name:ident: $($variant:ident = $method:ident,)*) => {
        enum $name {
            $($variant(
                <nessa_contract_cloud::methods::$method as nessa_product_values::Method>::Params,
            ),)*
        }

        impl $name {
            fn read(method: &str, params: serde_json::Value) -> Option<Self> {
                use nessa_contract_cloud::methods;
                use nessa_product_values::Method;
                match method {
                    $(<methods::$method as Method>::NAME => {
                        serde_json::from_value(params).ok().map(Self::$variant)
                    })*
                    _ => None,
                }
            }
        }
    };
}

pub(super) use cloud_params;

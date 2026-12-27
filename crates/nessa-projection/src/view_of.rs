pub trait ViewOf<T> {
    fn view_of(value: T) -> Self;
}

pub trait IntoView<V> {
    fn into_view(self) -> V;
}

impl<T, V: ViewOf<T>> IntoView<V> for T {
    fn into_view(self) -> V {
        V::view_of(self)
    }
}

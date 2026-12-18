namespace ns {
class Foo {
public:
    Foo();
    ~Foo();
    void bar();
    int inl() { return 1; }
    bool operator==(const Foo& o) const;
private:
    struct Inner { int a; };
};
int free_fn(int);
}

namespace a::b {
template <typename T>
class Box {
public:
    T get() const { return v; }
    T v;
};
}

ns::Foo::Foo() {}
ns::Foo::~Foo() {}
void ns::Foo::bar() { }
bool ns::Foo::operator==(const Foo& o) const { return true; }
int ns::free_fn(int x) { return x; }

template <typename T>
T twice(T x) { return x + x; }

static int file_local() { return 0; }

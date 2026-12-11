#include "gm/reference.h"

#include <cmath>
#include <stdexcept>

namespace gm {
namespace {

constexpr double kNormEps = 1e-5;

void matvec(const Tensor& t, const std::vector<double>& x, std::vector<double>& y) {
  const float* w = t.f32();
  y.assign(t.rows, 0.0);
  for (uint32_t r = 0; r < t.rows; r++) {
    double acc = 0;
    const float* row = w + size_t(r) * t.cols;
    for (uint32_t c = 0; c < t.cols; c++) acc += double(row[c]) * x[c];
    y[r] = acc;
  }
}

void rms_norm(const std::vector<double>& x, const Tensor& gain, std::vector<double>& out) {
  double ss = 0;
  for (double v : x) ss += v * v;
  double inv = 1.0 / std::sqrt(ss / double(x.size()) + kNormEps);
  out.resize(x.size());
  const float* g = gain.f32();
  for (size_t i = 0; i < x.size(); i++) out[i] = x[i] * inv * double(g[i]);
}

double silu(double v) { return v / (1.0 + std::exp(-v)); }

struct Layer {
  const Tensor *attn_norm, *wq, *wk, *wv, *wo, *ffn_norm, *w_gate, *w_up, *w_down;
};

class Runner {
 public:
  explicit Runner(const Weights& w) : c_(w.cfg) {
    for (uint32_t l = 0; l < c_.n_layers; l++) {
      std::string p = "l" + std::to_string(l) + ".";
      layers_.push_back({&w.get(p + "attn_norm"), &w.get(p + "wq"), &w.get(p + "wk"), &w.get(p + "wv"),
                         &w.get(p + "wo"), &w.get(p + "ffn_norm"), &w.get(p + "w_gate"), &w.get(p + "w_up"),
                         &w.get(p + "w_down")});
    }
    kcache_.assign(c_.n_layers, std::vector<double>(size_t(c_.max_seq) * c_.d_model));
    vcache_.assign(c_.n_layers, std::vector<double>(size_t(c_.max_seq) * c_.d_model));
    tok_ = &w.get("tok_emb");
    posemb_ = &w.get("pos_emb");
    out_norm_ = &w.get("out_norm");
    out_proj_ = &w.get("out_proj");
  }

  std::vector<double> embed(uint32_t token, uint32_t pos) const {
    std::vector<double> h(c_.d_model);
    const float* te = tok_->f32() + size_t(token) * c_.d_model;
    const float* pe = posemb_->f32() + size_t(pos) * c_.d_model;
    for (uint32_t i = 0; i < c_.d_model; i++) h[i] = double(te[i]) + double(pe[i]);
    return h;
  }

  void layer(uint32_t l, uint32_t pos, std::vector<double>& h) {
    const Layer& L = layers_[l];
    const uint32_t d = c_.d_model, nh = c_.n_heads, hd = d / nh;
    rms_norm(h, *L.attn_norm, x_);
    matvec(*L.wq, x_, q_);
    matvec(*L.wk, x_, k_);
    matvec(*L.wv, x_, v_);
    std::copy(k_.begin(), k_.end(), kcache_[l].begin() + size_t(pos) * d);
    std::copy(v_.begin(), v_.end(), vcache_[l].begin() + size_t(pos) * d);
    o_.assign(d, 0.0);
    std::vector<double> score(pos + 1);
    double inv_sqrt = 1.0 / std::sqrt(double(hd));
    for (uint32_t head = 0; head < nh; head++) {
      size_t off = size_t(head) * hd;
      double mx = -1e300;
      for (uint32_t j = 0; j <= pos; j++) {
        const double* kj = &kcache_[l][size_t(j) * d + off];
        double s = 0;
        for (uint32_t i = 0; i < hd; i++) s += q_[off + i] * kj[i];
        score[j] = s * inv_sqrt;
        mx = std::max(mx, score[j]);
      }
      double sum = 0;
      for (uint32_t j = 0; j <= pos; j++) {
        score[j] = std::exp(score[j] - mx);
        sum += score[j];
      }
      for (uint32_t j = 0; j <= pos; j++) {
        double p = score[j] / sum;
        const double* vj = &vcache_[l][size_t(j) * d + off];
        for (uint32_t i = 0; i < hd; i++) o_[off + i] += p * vj[i];
      }
    }
    matvec(*L.wo, o_, y_);
    for (uint32_t i = 0; i < d; i++) h[i] += y_[i];
    rms_norm(h, *L.ffn_norm, x_);
    matvec(*L.w_gate, x_, g_);
    matvec(*L.w_up, x_, u_);
    for (size_t i = 0; i < g_.size(); i++) g_[i] = silu(g_[i]) * u_[i];
    matvec(*L.w_down, g_, y_);
    for (uint32_t i = 0; i < d; i++) h[i] += y_[i];
  }

  // Returns (best token, margin to the runner-up).
  std::pair<uint32_t, double> output(const std::vector<double>& h) {
    rms_norm(h, *out_norm_, x_);
    matvec(*out_proj_, x_, y_);
    uint32_t best = 0;
    for (uint32_t i = 1; i < y_.size(); i++)
      if (y_[i] > y_[best]) best = i;
    double second = -1e300;
    for (uint32_t i = 0; i < y_.size(); i++)
      if (i != best) second = std::max(second, y_[i]);
    return {best, y_[best] - second};
  }

 private:
  NetConfig c_;
  std::vector<Layer> layers_;
  std::vector<std::vector<double>> kcache_, vcache_;
  const Tensor *tok_, *posemb_, *out_norm_, *out_proj_;
  std::vector<double> x_, q_, k_, v_, o_, y_, g_, u_;
};

Generation run(const Weights& w, const std::vector<uint32_t>& boundaries, const std::vector<uint32_t>& input,
               uint32_t max_new, bool to_f32_between, bool planted_skip) {
  validate_request(w.cfg, boundaries, input, max_new);
  Runner r(w);
  Generation g;
  g.min_margin = 1e300;
  uint32_t pos = 0;
  uint32_t next = 0;
  auto forward = [&](uint32_t token) {
    std::vector<double> h = r.embed(token, pos);
    for (size_t s = 0; s + 1 < boundaries.size(); s++) {
      uint32_t end = boundaries[s + 1];
      if (planted_skip && s + 2 == boundaries.size()) end--;  // last stage forgets its last layer
      for (uint32_t l = boundaries[s]; l < end; l++) r.layer(l, pos, h);
      if (to_f32_between && s + 2 < boundaries.size())
        for (double& v : h) v = double(float(v));
    }
    pos++;
    return h;
  };
  for (size_t i = 0; i < input.size(); i++) {
    auto h = forward(input[i]);
    if (i + 1 == input.size()) {
      auto [tok, margin] = r.output(h);
      next = tok;
      g.min_margin = std::min(g.min_margin, margin);
    }
  }
  for (uint32_t k = 0; k < max_new; k++) {
    g.tokens.push_back(next);
    if (k + 1 == max_new) break;
    auto h = forward(next);
    auto [tok, margin] = r.output(h);
    next = tok;
    g.min_margin = std::min(g.min_margin, margin);
  }
  return g;
}

}  // namespace

void validate_request(const NetConfig& c, const std::vector<uint32_t>& boundaries,
                      const std::vector<uint32_t>& input, uint32_t max_new) {
  if (input.empty()) throw std::invalid_argument("empty input sequence");
  if (max_new == 0) throw std::invalid_argument("max_new must be positive");
  if (input.size() + max_new > c.max_seq) throw std::invalid_argument("request longer than the network allows");
  for (uint32_t t : input)
    if (t >= c.vocab) throw std::invalid_argument("token out of range");
  if (boundaries.size() < 2 || boundaries.front() != 0 || boundaries.back() != c.n_layers)
    throw std::invalid_argument("stage boundaries must start at 0 and end at the layer count");
  for (size_t i = 1; i < boundaries.size(); i++)
    if (boundaries[i] <= boundaries[i - 1]) throw std::invalid_argument("stage boundaries must increase");
}

Generation reference_generate(const Weights& w, const std::vector<uint32_t>& input, uint32_t max_new) {
  return run(w, {0, w.cfg.n_layers}, input, max_new, false, false);
}

Generation staged_generate(const Weights& w, const std::vector<uint32_t>& boundaries,
                           const std::vector<uint32_t>& input, uint32_t max_new, bool planted_skip) {
  return run(w, boundaries, input, max_new, true, planted_skip);
}

}  // namespace gm
